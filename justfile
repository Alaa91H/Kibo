# Kibo — أوامر التطوير (تعمل على Linux/WSL من جذر المستودع)

# اعرض الأوامر المتاحة
default:
    @just --list

# تنسيق الكود
fmt:
    cargo fmt --manifest-path spikes/Cargo.toml --all

# الفحص الكامل: تنسيق + clippy بلا تحذيرات + اختبارات كل نماذج المرحلة 0
check:
    cargo fmt --manifest-path spikes/Cargo.toml --all -- --check
    bash scripts/check-spikes.sh

# بناء كل النماذج (مجلد هدف لكل crate كما في check-spikes.sh)
build *crates:
    #!/usr/bin/env bash
    set -euo pipefail
    get() { echo "$HOME/kibo-target-${1#kibo-}"; }
    list="{{crates}}"; [ -z "$list" ] && list="kibo-probe kibo-inject kibo-overlay kibo-sni kibo-clip kibo-inputsrc kibo-atspi"
    for c in $list; do
      echo "== build $c =="
      CARGO_TARGET_DIR="$(get "$c")" cargo build --manifest-path spikes/Cargo.toml -p "$c"
    done
