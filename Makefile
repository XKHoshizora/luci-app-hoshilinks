# SPDX-License-Identifier: GPL-3.0-only
PYTHON ?= python3
export PYTHONDONTWRITEBYTECODE := 1

.PHONY: check smoke package demo
check:
	cargo fmt --all --check
	cargo clippy --locked --all-targets -- -D warnings
	cargo test --locked
	node --test tests/chart.test.cjs
	$(PYTHON) -m unittest discover -s tests -p 'test*.py' -v

smoke:
	@test -n "$$HOSHILINKS_TEST_CORE" && test -x "$$HOSHILINKS_TEST_CORE" || (echo 'Set HOSHILINKS_TEST_CORE to a verified native Mihomo executable' >&2; exit 1)
	cargo test --locked live_core::isolated_mihomo -- --ignored --exact

package: check
	$(PYTHON) tools/package.py

demo:
	$(PYTHON) tools/preview.py
