SHELL := /bin/bash
export TEST_DATABASE_URL ?= postgres://koy:koy@127.0.0.1:55432/koy
export ANDROID_HOME ?= $(HOME)/Android/Sdk
export NDK_HOME ?= $(ANDROID_HOME)/ndk/27.2.12479018
export JAVA_HOME ?= /usr/lib/jvm/java-21-openjdk-amd64
ENGINE ?= $(shell command -v docker || command -v podman)

.PHONY: help setup db dev test e2e onchain-e2e testnet-smoke lint android-debug android-release contracts-test pq-test contracts-deploy-testnet sdk-build site images deploy-app deploy-relayer backup release
help: ## List commands
	@grep -E '^[a-z0-9-]+:.*##' $(MAKEFILE_LIST) | sed 's/:.*## /\t/' | expand -t 28
setup: ## Install dependencies and prover files
	git submodule update --init --recursive
	pnpm install --frozen-lockfile
	cargo build --release -p koy-sign
	pnpm --filter @koy/sdk build
	pnpm exec playwright install chromium --only-shell
	@[ -f .env ] || cp .env.example .env
db: ## Start a local Postgres on port 55432
	@$(ENGINE) start koy-test-pg >/dev/null 2>&1 || $(ENGINE) run -d --name koy-test-pg -p 127.0.0.1:55432:5432 -e POSTGRES_USER=koy -e POSTGRES_PASSWORD=koy -e POSTGRES_DB=koy docker.io/library/postgres:17-alpine >/dev/null
	@until $(ENGINE) exec koy-test-pg pg_isready -U koy >/dev/null 2>&1; do sleep 1; done
dev: db ## API in demo mode and web app with reload
	set -a; . ./.env; set +a; trap 'kill 0' EXIT; cargo run -p koy-api & pnpm --filter @koy/web dev
test: db contracts-test ## Unit and integration tests
	cargo test --workspace
	pnpm -r test
e2e: db ## Browser tests, demo payments
	scripts/e2e.sh
onchain-e2e: db ## Browser to contracts on a local fork of Base Sepolia
	scripts/onchain-e2e.sh
testnet-smoke: ## Containers against the real Base Sepolia (spends testnet ETH)
	scripts/testnet-smoke.sh
lint: ## Formatting, types and static checks
	cargo clippy --workspace --all-targets -- -D warnings
	pnpm exec eslint .
	pnpm -r typecheck
	cd contracts && forge fmt --check
contracts-test: ## Unit and fuzz tests; fork tests run with FORK=1
	cd contracts && forge test $(if $(FORK),,--no-match-path '*ork*')
pq-test: ## Post-quantum membership proof: circuit and contracts (minutes)
	cd crates/koy-members-stark && cargo test --release
	cd contracts && FOUNDRY_PROFILE=pq forge test
contracts-deploy-testnet: ## Deploy to Base Sepolia. Needs CONTRACT_OWNER, ATTESTER_ADDRESS, ACCOUNT
	cd contracts && forge script script/Deploy.s.sol --rpc-url $${EVM_RPC_URL:-https://sepolia.base.org} --account $${ACCOUNT:?keystore name} --broadcast
sdk-build: ## Regenerate OpenAPI types and build the SDK
	scripts/gen-openapi.sh
site: ## Build web app, public site and API reference
	scripts/build-site.sh
images: ## Build the server images locally
	$(ENGINE) build -f infra/rust.Dockerfile --build-arg BIN=koy-api -t koy-api:0.1.0 .
	$(ENGINE) build -f infra/rust.Dockerfile --build-arg BIN=koy-relayer -t koy-relayer:0.1.0 .
	$(ENGINE) build -f infra/web.Dockerfile -t koy-web:0.1.0 .
android-debug: ## Debug APK
	cd apps/android && pnpm tauri android build --debug --apk --target aarch64 --ci
android-release: ## Signed release APK into release/
	scripts/android-release.sh
deploy-app: ## Deploy VPS 01. Needs HOST=user@server
	scripts/deploy.sh app
deploy-relayer: ## Deploy VPS 02. Needs HOST=user@server
	scripts/deploy.sh relayer
backup: ## Encrypted database backup. Needs HOST and AGE_RECIPIENT
	scripts/backup.sh
release: lint test e2e site android-release ## All checks, then the release files
	@cat release/SHA256SUMS
