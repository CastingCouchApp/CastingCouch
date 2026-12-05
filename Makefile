# CastingCouch — lokale Build-Targets (Tauri 2 + Canvas Overlay)
# Voraussetzung: Node 18+, Rust stable, Plattform-Toolchain (Windows: WebView2; macOS: Xcode CLT)

TAURI_DIR  := tauri-app
CANVAS_DIR := $(TAURI_DIR)/overlay/CanvasOverlay

ifeq ($(OS),Windows_NT)
PWSH ?= powershell
else
PWSH ?= pwsh
endif

.PHONY: help install dev test build build-nsis build-dmg canvas canvas-dev canvas-test ci release clean \
	tauri-install tauri-dev tauri-test tauri-build tauri-build-nsis tauri-build-dmg tauri-ci tauri-release

help:
	@echo "Targets:"
	@echo "  make help        - diese Übersicht"
	@echo "  make install     - npm-Abhängigkeiten (tauri-app + Canvas Overlay)"
	@echo "  make dev         - Tauri + React Dev-Server"
	@echo "  make test        - Overlay-, Frontend- und Rust-Tests"
	@echo "  make build       - Release-Binary ohne Installer"
	@echo "  make build-nsis  - Windows-NSIS-Installer"
	@echo "  make build-dmg   - macOS-DMG"
	@echo "  make canvas      - Canvas Overlay bundlen"
	@echo "  make canvas-dev  - Overlay-Editor im Browser (Hot-Reload, Mock-Events)"
	@echo "  make canvas-test - Overlay Typecheck + Tests"
	@echo "  make ci          - canvas-test + test"
	@echo "  make release     - Installer nach artifacts/tauri (NSIS/MSI bzw. DMG, pwsh)"
	@echo "  make clean       - artifacts/ löschen"
	@echo ""
	@echo "Aliasse: tauri-install/-dev/-test/-build/-build-nsis/-build-dmg/-ci/-release"
	@echo "Tag-Pipeline (.github/workflows/release.yml): Tauri NSIS/MSI/DMG + signierte Manifeste"

install:
	$(MAKE) -C $(TAURI_DIR) install

dev:
	$(MAKE) -C $(TAURI_DIR) dev

test:
	$(MAKE) -C $(TAURI_DIR) test

build:
	$(MAKE) -C $(TAURI_DIR) build

build-nsis:
	$(MAKE) -C $(TAURI_DIR) build-nsis

build-dmg:
	$(MAKE) -C $(TAURI_DIR) build-dmg

canvas:
	@cd $(CANVAS_DIR) && npm ci --prefer-offline --no-audit --no-fund 2>/dev/null || (cd $(CANVAS_DIR) && npm install --no-audit --no-fund)
	cd $(CANVAS_DIR) && npm run build

canvas-dev:
	@cd $(CANVAS_DIR) && npm ci --prefer-offline --no-audit --no-fund 2>/dev/null || (cd $(CANVAS_DIR) && npm install --no-audit --no-fund)
	cd $(CANVAS_DIR) && npm run dev

canvas-test: canvas
	cd $(CANVAS_DIR) && npm run typecheck && npm test

ci: canvas-test test

release:
	@command -v $(PWSH) >/dev/null 2>&1 || { echo "$(PWSH) nicht gefunden"; exit 1; }
	$(PWSH) -NoProfile -ExecutionPolicy Bypass -File ./build/Build-Tauri-Release.ps1

clean:
	rm -rf artifacts

tauri-install: install
tauri-dev: dev
tauri-test: test
tauri-build: build
tauri-build-nsis: build-nsis
tauri-build-dmg: build-dmg
tauri-ci: ci
tauri-release: release
