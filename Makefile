.PHONY: packages release engine-packages steam-linux appimage deb ppa-source flatpak msi apk apk-unsigned aab icons version-check version-sync version-plan version-next
packages: deb flatpak appimage msi apk

# 기본 엔진 대상은 빌드 호스트다. ENGINE_TARGETS로 같은 릴리스에 포함할 대상을 선택한다.
ENGINE_KIT ?= build/amm-engines/release.zip
release: packages engine-packages

engine-packages:
	python3 tools/prepare-amm-engines.py $(foreach arch,$(ENGINE_TARGETS),--target $(arch)) $(ENGINE_PREPARE_ARGS) --bundle "$(ENGINE_KIT)"
	python3 tools/package-amm-plugins.py "$(ENGINE_KIT)" $(ENGINE_PACKAGE_ARGS)

# Steam depot은 일반 배포본과 달리 Valve SDK 안에서만 빌드한다.
steam-linux:
	bash tools/package-steam-linux.sh

ppa-source: version-check
	python3 tools/ppa.py

deb:
	./tools/package-deb.sh

appimage:
	bash tools/package-appimages.sh

flatpak:
	./tools/package-flatpak.sh

msi:
	./tools/package-msi.sh

apk:
	./tools/build-android.sh

apk-unsigned:
	bash tools/build-android.sh apk-unsigned

aab:
	bash tools/build-android.sh aab

version-check:
	python3 tools/release_version.py check

version-sync:
	python3 tools/release_version.py sync

# 머지 직전 한 번만 결정한다. 플랫폼별 패키징은 확정된 번호로 반복 가능하다.
VERSION_BASE ?= main
VERSION_ARGS = --base "$(VERSION_BASE)" $(if $(ADDED),--added $(ADDED)) $(if $(MIGRATION),--migration $(MIGRATION)) $(if $(RELEASE_VERSION),--set "$(RELEASE_VERSION)")

version-plan version-next:
	@python3 tools/release_version.py $(@:version-%=%) $(VERSION_ARGS)

icons:
	./tools/render-icon.sh
