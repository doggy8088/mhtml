# Common tasks for mhtml. Run `make` (or `make help`) to list them.

.DEFAULT_GOAL := help
# Chrome/Chromium used by `make screenshots` (override for other systems)
CHROME ?= /Applications/Google Chrome.app/Contents/MacOS/Google Chrome
# Every theme folder is a built-in theme, except the shared templates in default/;
# auto has no folder of its own (it is light and dark together).
BUILTIN_THEMES := auto $(filter-out default,$(sort $(patsubst assets/themes/%/style.css,%,$(wildcard assets/themes/*/style.css))))
# Themes `make screenshots` takes a picture of
SHOTS ?= $(filter-out auto,$(BUILTIN_THEMES))

.PHONY: help build release run preview example themes themes-builtin themes-custom screenshots site site-wasm site-serve site-test site-images test test-rust test-npm fmt fmt-check lint check \
        extensions extension-test extension-browser-test extension-pack extension-safari extension-cws extension-cws-images \
        quicklook quicklook-install quicklook-uninstall quicklook-status quicklook-package macos-pkg \
        install uninstall npm-pack bump version version-check tag clean

CARGO ?= cargo
NPM   ?= npm
QUICKLOOK_ARCH ?= $(shell uname -m | sed 's/x86_64/x64/')

# Arguments passed to the binary by `make run`, e.g. make run ARGS="examples/example.md out.html --theme dark"
ARGS ?= examples/example.md --no-open

CARGO_VERSION := $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
NPM_VERSION   := $(shell node -p "require('./npm/package.json').version" 2>/dev/null)

help: ## Show this help
	@awk 'BEGIN {FS = ":.*## "} /^[a-zA-Z_-]+:.*## / {printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

build: ## Debug build
	$(CARGO) build

release: ## Optimized release build (target/release/mhtml)
	$(CARGO) build --release

run: ## Run the CLI: make run ARGS="a.md out.html --theme dark"
	$(CARGO) run -- $(ARGS)

preview: ## Preview examples/example.md in the browser
	$(CARGO) run -- examples/example.md --toc

example: ## Render examples/example.md to target/example.html
	@mkdir -p target
	$(CARGO) run -q -- --no-config examples/example.md target/example.html --toc

themes: ## List every theme you can pass to --theme, with example commands
	@echo "Built-in themes:"
	@printf '  %s\n' $(BUILTIN_THEMES)
	@echo "Custom themes:"
	@names="$$($(MAKE) -s --no-print-directory themes-custom)" || exit 1; \
	[ -z "$$names" ] || echo "$$names" | sed 's/^/  /'
	@echo "Examples (after 'make install', 'mhtml' does the same as 'cargo run -q --'):"
	@echo "  cargo run -q -- examples/example.md --theme airmail                       # preview in the browser"
	@echo "  cargo run -q -- examples/example.md --theme night-market --toc            # with a table of contents"
	@echo "  cargo run -q -- examples/screenshot.md target/tiles.html --theme majolica # write a file"
	@echo "  cargo run -q -- --init-theme corp                                         # create your own theme"
	@echo "  cargo run -q -- examples/example.md --theme corp                          # and use it"

themes-builtin: ## List the built-in themes, one name per line
	@printf '%s\n' $(BUILTIN_THEMES)

themes-custom: ## List your own themes (created with mhtml --init-theme)
	@config="$$($(CARGO) run -q -- --print-config-path)" || exit 1; \
	dir="$$(dirname "$$config")/themes"; found=; \
	for theme in "$$dir"/*/; do \
		[ -d "$$theme" ] || continue; \
		found=1; basename "$$theme"; \
	done; \
	[ -n "$$found" ] || echo "(none in $$dir)" >&2

screenshots: release ## Regenerate docs/screenshot-*.png (needs Chrome; set CHROME=..., SHOTS="light dark")
	@mkdir -p target/shots
	@for t in $(SHOTS); do \
		./target/release/mhtml --no-config examples/screenshot.md target/shots/$$t.html --theme $$t --lang zh-TW && \
		"$(CHROME)" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=2 \
			--window-size=860,665 --screenshot=docs/screenshot-$$t.png "file://$(CURDIR)/target/shots/$$t.html"; \
	done

# WebAssembly needs the rustup toolchain. Remap source paths so panic locations
# in the distributed module don't contain the builder's home or checkout path.
site-wasm: ## Build the library for the browser (rustup target add wasm32-unknown-unknown)
	root="$$(pwd -P)" && cd site/wasm && RUSTC="$$(rustup which rustc)" "$$(rustup which cargo)" \
		build --release --target wasm32-unknown-unknown \
		--config "target.wasm32-unknown-unknown.rustflags=['--remap-path-prefix=$$root=/mhtml', '--remap-path-prefix=$${CARGO_HOME:-$$HOME/.cargo}=/cargo']"

site: build site-wasm ## Build the website into site/dist
	node site/build.mjs

site-serve: site ## Build the website and serve it at http://localhost:4173
	python3 -m http.server 4173 --bind 127.0.0.1 --directory site/dist

site-test: site ## Build the website and run its tests
	cd site/wasm && $(CARGO) test
	node --test site/test/*.test.mjs

site-images: ## Regenerate the website's icons and social cards (needs Chrome and ImageMagick)
	CHROME="$(CHROME)" node site/images.mjs

extension/node_modules/.installed: extension/package.json extension/package-lock.json
	cd extension && $(NPM) ci --ignore-scripts --no-audit --no-fund
	touch $@

extensions: site-wasm extension/node_modules/.installed ## Build unpacked browser extensions into extension/dist
	cd extension && $(NPM) run build

extension-test: extensions ## Test extension settings, GitHub URLs and packaged assets
	cd extension && $(NPM) test

extension-browser-test: extension-test ## Load the extension in Playwright Chromium (see extension/README.md)
	cd extension && $(NPM) run test:browser

extension-pack: extensions ## Create a separate ZIP archive per browser
	@for browser in chrome edge firefox safari; do \
		(cd extension/dist/$$browser && zip -q -X -r -FS "../mhtml-$$browser.zip" .) || exit 1; \
	done

extension-cws: extension-test site ## Prepare the Chrome Web Store package, listing, images and public pages locally
	node extension/cws/prepare.mjs

extension-cws-images: extensions ## Refresh the store artwork and captures (needs Playwright Chromium and public GitHub)
	node extension/cws/capture.mjs

extension-safari: extensions ## Generate the Safari host apps for macOS and iOS (requires Xcode)
	@if [ ! -d target/safari/mhtml ]; then \
		mkdir -p target/safari && \
		xcrun safari-web-extension-packager extension/dist/safari --project-location target/safari \
			--app-name mhtml --bundle-identifier com.miniasp.mhtml --swift --no-open --no-prompt; \
	fi
	@echo "Safari project: target/safari/mhtml/mhtml.xcodeproj"

quicklook: ## Build the macOS Quick Look host app and extension (QUICKLOOK_ARCH=arm64|x64)
	./quicklook/scripts/build.sh --arch "$(QUICKLOOK_ARCH)" --signing auto

quicklook-install: quicklook ## Build, sign, install, and register the local macOS Quick Look app
	MHTML_QUICKLOOK_ALLOW_DEV_SIGNING=1 $(CARGO) run -- install-quicklook \
		--from "quicklook/build/$(QUICKLOOK_ARCH)/mhtml Quick Look.app" --force

quicklook-uninstall: ## Unregister and remove the local macOS Quick Look app
	$(CARGO) run -- uninstall-quicklook

quicklook-status: ## Show macOS Quick Look installation, version, theme, and enablement status
	$(CARGO) run -- quicklook-status

quicklook-package: ## Build, Developer ID sign, notarize, and package Quick Look (QUICKLOOK_ARCH=arm64|x64)
	./quicklook/scripts/package.sh --arch "$(QUICKLOOK_ARCH)"

macos-pkg: ## Build, sign, notarize, and package the Universal macOS .pkg installer (CLI + Quick Look)
	./quicklook/scripts/package-pkg.sh

test: test-rust test-npm test-scripts ## Run all tests

test-rust: ## Rust unit and integration tests
	$(CARGO) test --all-targets

test-npm: ## npm wrapper tests
	cd npm && $(NPM) test

test-scripts: ## Release script tests
	node --test scripts/*.test.js

fmt: ## Format the code
	$(CARGO) fmt

fmt-check: ## Check formatting (as CI does)
	$(CARGO) fmt --check

lint: ## Clippy with warnings as errors (as CI does)
	$(CARGO) clippy --all-targets -- -D warnings

check: fmt-check lint test ## Run Rust, npm and release script checks

install: ## Install mhtml from this checkout into ~/.cargo/bin
	$(CARGO) install --path . --locked

uninstall: ## Remove the cargo-installed mhtml
	$(CARGO) uninstall mhtml

npm-pack: ## Dry-run the npm package contents
	cp LICENSE README.md npm/
	cd npm && $(NPM) pack --dry-run; status=$$?; rm -f LICENSE README.md; exit $$status

bump: ## Bump the version in Cargo.toml, npm/package.json and all Cargo.lock files: make bump LEVEL=patch|minor|major
	@test -n "$(LEVEL)" || { echo "usage: make bump LEVEL=patch|minor|major"; exit 1; }
	node scripts/bump-version.js $(LEVEL)
	$(CARGO) check --quiet
	cd site/wasm && $(CARGO) update --quiet mhtml
	cd quicklook/ffi && $(CARGO) update --quiet mhtml
	cd windows && $(CARGO) update --quiet mhtml
	@$(MAKE) --no-print-directory version-check

version: ## Show the Cargo and npm versions
	@echo "Cargo.toml:        $(CARGO_VERSION)"
	@echo "npm/package.json:  $(NPM_VERSION)"

version-check: ## Fail unless Cargo.toml and npm/package.json agree
	@if [ "$(CARGO_VERSION)" != "$(NPM_VERSION)" ]; then \
		echo "Version mismatch: Cargo.toml=$(CARGO_VERSION) npm/package.json=$(NPM_VERSION)"; exit 1; \
	fi
	@echo "Versions match: $(CARGO_VERSION)"

tag: check version-check ## Create the local release tag vX.Y.Z (push it yourself to release)
	@test -z "$$(git status --porcelain)" || { echo "Working tree is not clean"; exit 1; }
	git tag -a "v$(CARGO_VERSION)" -m "Release v$(CARGO_VERSION)"
	@echo "Created v$(CARGO_VERSION). Publish with: git push origin v$(CARGO_VERSION)"

clean: ## Remove build artifacts
	$(CARGO) clean
	rm -rf npm/vendor
