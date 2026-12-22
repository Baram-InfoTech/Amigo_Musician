"""Run the official ACE-Step 1.5 Base Lego handler in a separate, offline interpreter."""
import json
import os
from pathlib import Path
import sys

MODEL = "acestep-v15-base"
REQUIRED = (MODEL + "/model.safetensors", MODEL + "/silence_latent.pt",
            "vae/diffusion_pytorch_model.safetensors", "Qwen3-Embedding-0.6B/model.safetensors")


def adjust_register(notes, center):
    """Transpose the whole phrase by octaves while preserving all intervals."""
    if center is None or not notes:
        return 0
    keys = sorted(n["key"] for n in notes)
    octaves = round((center - keys[len(keys)//2]) / 12)
    shift = 12 * max(-(keys[0] // 12), min((127 - keys[-1]) // 12, octaves))
    for n in notes:
        n["key"] += shift
    return shift


def isolate_region(pcm, rate, start, end):
    # Outside the mask the handler may return the input mix. Keep the
    # stem aligned to the score but exclude that mix from pitch tracking.
    pcm = pcm.copy()
    pcm[:round(start*rate)] = 0
    pcm[round(end*rate):] = 0
    return pcm


def local_handler(root, source):
    os.environ.update(HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1",
                      ACESTEP_CHECKPOINTS_DIR=str(root/"checkpoints"))
    import numpy as np
    import soundfile as sf
    if sf.info(source).duration > 600:
        raise ValueError("Lego는 최대 10분의 연주를 지원합니다.")
    with sf.SoundFile(source) as stream:
        if not any(np.max(np.abs(chunk)) > 1e-5 for chunk in stream.blocks(48000)):
            raise ValueError("입력 연주가 무음입니다. 음소거와 솔로 설정을 확인하세요.")
    sys.path.insert(0, str(root))
    import torch
    if torch.version.hip:
        # FP32 exhausts 16 GiB on gfx1201. Keep the upstream default elsewhere,
        # since ROCm reports BF16 support even on iGPUs with incomplete kernels.
        if torch.cuda.is_available():
            arch = getattr(torch.cuda.get_device_properties(0), "gcnArchName", "")
            if arch.partition(":")[0] == "gfx1201":
                os.environ.setdefault("ACESTEP_ROCM_DTYPE", "bfloat16")
        # Use native SDPA. Some ROCm wheels ship an optional AITER build that
        # fails during the VAE import when the HIP version string has a prefix.
        from diffusers.utils import import_utils
        import_utils._aiter_available = False
    from acestep.handler import AceStepHandler

    class LocalHandler(AceStepHandler):
        # Upstream's generic installer also fetches Turbo and the 5Hz LM. Direct
        # Lego conditions on audio and uses neither. Check only its local weights.
        def _ensure_models_present(self, *, checkpoint_path, config_path, **kwargs):
            for name in REQUIRED:
                if not (checkpoint_path/name).is_file():
                    raise FileNotFoundError(name)
            return None

    handler = LocalHandler()
    # PyTorch on Apple Silicon can expose MPS even when CPU was selected.
    owner = root / ".amigo-lego-v1"
    device = "cpu" if owner.is_file() and owner.read_text().strip() == "cpu" else "auto"
    info, ok = handler.initialize_service(project_root=str(root), config_path=MODEL, device=device,
                                          use_flash_attention=False, use_mlx_dit=False,
                                          offload_to_cpu=torch.cuda.is_available())
    if not ok:
        raise RuntimeError(info)
    return handler


def generate(root, source, output, settings):
    handler = local_handler(root, source)
    import numpy as np
    import soundfile as sf
    import torch
    duration = sf.info(source).duration
    start, end = settings.get("seconds") or (0., duration)
    if not 0 <= start < end <= duration + .001:
        raise ValueError("작곡 구간이 연주 범위를 벗어났습니다.")
    instrument = settings["family"].upper()
    with torch.inference_mode():
        result = handler.generate_music(
            task_type="lego", src_audio=str(source), captions=settings["instrument"] + ". " + settings["prompt"],
            instruction=f"Generate the {instrument} track based on the audio context:",
            bpm=round(settings["bpm"]), vocal_language="unknown", lyrics="[Instrumental]",
            repainting_start=start, repainting_end=end, audio_duration=duration,
            seed=settings["seed"], use_random_seed=False, batch_size=1,
            inference_steps=32, guidance_scale=7., shift=3., chunk_mask_mode="explicit")
    if not result.get("success"):
        raise RuntimeError(result.get("error") or result.get("status_message"))
    audio = result["audios"][0]
    rate = audio["sample_rate"]
    pcm = audio["tensor"].float().cpu().numpy().T[:round(rate*duration)]
    if settings.get("seconds"):
        pcm = isolate_region(pcm, rate, start, end)
    if not np.isfinite(pcm).all() or np.max(np.abs(pcm)) < 1e-5 or len(pcm) < rate*(duration-.25):
        raise ValueError("Lego 출력이 무음이거나 원곡보다 짧습니다.")
    pcm *= .89 / np.max(np.abs(pcm))
    sf.write(output, pcm, rate, subtype="PCM_24")
    return pcm, rate


if __name__ == "__main__":
    home, src, dst, config = map(Path, sys.argv[1:])
    from ace_transcribe import melody
    options = json.loads(config.read_bytes())
    samples, sr = generate(home, src, dst, options)
    notes = melody(samples, sr, options["family"], options["timeline"])
    options["transpose"] = adjust_register(notes, options.get("register"))
    if not notes:
        raise ValueError("독주에서 선율을 찾지 못했습니다. 악기나 프롬프트를 바꿔 보세요.")
    dst.with_name("result.json").write_text(
        json.dumps(dict(notes=notes, options=options), allow_nan=False), encoding="utf-8")
