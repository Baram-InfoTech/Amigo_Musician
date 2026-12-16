// 시간축 맨 앞의 direct개 파티션은 CPU가 맡는다. 그 이후의 입력은
// 미리 알고 있으므로 지연을 늘리지 않고 여러 미래 블록을 한 번에 계산한다.
@group(0) @binding(0) var<storage, read> ir: array<vec2f>;
@group(0) @binding(1) var<storage, read> ring: array<vec2f>;
@group(0) @binding(2) var<storage, read> cfg: array<u32>;
@group(0) @binding(3) var<storage, read_write> tail: array<vec2f>;

@compute @workgroup_size(128)
fn convolve(@builtin(global_invocation_id) gid:vec3u) {
    let bin=gid.x;
    let lane=gid.y;
    let future=gid.z;
    let parts=cfg[0];
    let channels=cfg[1];
    let base=(lane%cfg[2])*parts;
    var at=cfg[3]+parts+future-cfg[4];
    if(at>=parts){at-=parts;}
    var sum=vec2f(0.);
    for(var j=cfg[4];j<parts;j++){
        let h=ir[(base+j)*512u+bin];
        let x=ring[(lane*parts+at)*512u+bin];
        sum+=vec2f(h.x*x.x-h.y*x.y,h.x*x.y+h.y*x.x);
        at=select(at-1u,parts-1u,at==0u);
    }
    tail[(future*channels+lane)*512u+bin]=sum;
}
