# SPDX-License-Identifier: GPL-3.0-only
PYTHON ?= python3
export PYTHONDONTWRITEBYTECODE := 1

.PHONY: check check-controls check-advanced check-ui smoke smoke-rules package demo
check:
	cargo fmt --all --check
	cargo clippy --locked --all-targets -- -D warnings
	cargo test --locked
	node --test tests/chart.test.cjs
	$(PYTHON) -m unittest discover -s tests -p 'test*.py' -v
	@$(MAKE) --no-print-directory check-controls ALLOW_MISSING_LUA=1

check-advanced:
	cargo build --locked
	$(PYTHON) tests/advanced_flow.py "$${CARGO_TARGET_DIR:-target}/debug/hlctl" --expiry

check-ui:
	PYTHON="$(PYTHON)" node tests/advanced_ui.cjs

check-controls:
	@for bin in "$$LUA51" lua5.1 lua luajit; do \
		if [ -n "$$bin" ] && command -v "$$bin" >/dev/null 2>&1 && "$$bin" -e 'assert(_VERSION=="Lua 5.1")' 2>/dev/null; then \
			"$$bin" tests/controls.lua luci/hoshilinks.lua; exit $$?; fi; \
	done; echo "LuCI control tests skipped. Install Lua 5.1 or set LUA51." >&2; test "$(ALLOW_MISSING_LUA)" = 1

smoke-rules:
	@test -x "$$HOSHILINKS_TEST_CORE" && test -n "$$HOSHILINKS_TEST_RULES" && test -s "$$HOSHILINKS_TEST_RULES/geosite.mrs" && test -s "$$HOSHILINKS_TEST_RULES/geoip.mrs" || (echo 'Set HOSHILINKS_TEST_CORE and HOSHILINKS_TEST_RULES with both local CN fixtures' >&2; exit 1)
	cargo test --locked region::tests::offline_pair_and_hot_reload -- --ignored --exact
	cargo test --locked live_core::offline_public_first_install -- --ignored --exact

smoke:
	@test -n "$$HOSHILINKS_TEST_CORE" && test -x "$$HOSHILINKS_TEST_CORE" || (echo 'Set HOSHILINKS_TEST_CORE to a verified native Mihomo executable' >&2; exit 1)
	cargo test --locked live_core::isolated_mihomo -- --ignored --exact

package: check
	$(PYTHON) tools/package.py

demo:
	$(PYTHON) tools/preview.py
