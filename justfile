# Kibo — أوامر التطوير (تعمل على Linux/WSL من جذر المستودع)

# اعرض الأوامر المتاحة
default:
    @just --list

# تنسيق الكود (spikes + منتج)
fmt:
    cargo fmt --manifest-path spikes/Cargo.toml --all
    cargo fmt --all

# الفحص الكامل: تنسيق + clippy بلا تحذيرات + اختبارات (نماذج المرحلة 0 + منتج M1)
check:
    bash scripts/check-spikes.sh
    bash scripts/check-product.sh

# اختبارات M1 التكاملية (تتطلب Sway/grim/xdotool/Xvfb/openbox في WSL)
test-m1-sway:
    bash scripts/test-m1-sway.sh

test-m1-x11:
    bash scripts/test-m1-x11.sh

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
