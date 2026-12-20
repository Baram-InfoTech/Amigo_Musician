[ACE Music](https://acemusic.ai) V1 Flash 및 Lego 연동은 선택 기능입니다. 모델은 포함되지 않으며 이용 조건에 동의한 후 공식 배포처에서 내려받습니다.

## 설치와 검증

- Linux는 DEB, Flatpak 또는 앱별 x86_64 AppImage, Windows는 MSI 또는 포터블 ZIP을 선택하세요. Windows 실행 파일과 MSI에는 Authenticode 서명이 없어 게시자 확인 경고가 표시될 수 있습니다.
- AppImage는 실행 권한을 준 뒤 여세요. 앱 메뉴 등록은 `--desktop-integration`으로 선택할 수 있습니다.
- Android는 기존 정식 키로 서명한 APK를 사용하세요. 뮤지션은 데스크톱 전용입니다.
- Godot과 Unreal은 ZIP, Unity는 TGZ를 사용합니다. 오프라인 설명서는 `amigo-handbook.zip`을 풀고 `musician-guide/index.html`을 여세요.
- [매뉴얼](https://baram-infotech.github.io/Amigo_Musician/) · [튜토리얼](https://baram-infotech.github.io/Amigo_Musician/tutorial.html) · [음원 고지](https://github.com/Baram-InfoTech/Amigo_Musician/blob/main/MUSIC.md)

## Installation and verification

Optional integration with [ACE Music](https://acemusic.ai) V1 Flash and Lego requires a separate model download after accepting the terms.

Choose DEB, Flatpak or individual x86_64 AppImages for Linux, MSI or portable ZIP for Windows, or the signed Android APK. Musician runs on desktop only. Windows packages lack Authenticode signatures and may show an unknown publisher warning. Use the ZIP plugins for Godot and Unreal or the TGZ for Unity. For offline help, extract `amigo-handbook.zip` and open `musician-guide/index.html`.

Allow execution before opening an AppImage. Use `--desktop-integration` for optional menu integration.

공개키 지문을 별도 경로에서 대조하세요. Verify the fingerprint independently before importing.

```text
0E3C CBD6 116D 2C46 7C9D  07D0 1DA1 0AD7 B448 32D0
```

```sh
gpg --show-keys --fingerprint amigo-release-public.asc
gpg --import amigo-release-public.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
```
