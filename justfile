# Every recipe runs in the Nix dev shell (`direnv allow`, or `nix develop`).
spec_tool := ".agents/skills/afe-spec/scripts/spec.ts"
set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

default:
    @just --list

# Read-only snapshot of the repo, first thing in a session
context:
    bash .agents/skills/afe-get-context/scripts/context.sh

# Every gate: format, lint, tests, specs
verify *args:
    bash .agents/skills/afe-verify/scripts/gate.sh {{args}}

fmt:
    cargo fmt --all

lint:
    cargo clippy --workspace --all-targets --locked -- -D warnings

test *args:
    cargo test --workspace --locked {{args}}

# Build afe-lock, then add its background service and menu entry for you
[linux]
install:
    cargo build --release --locked -p afe-lock-app
    # Keeps the libraries it runs with from being cleaned away.
    -nix develop --profile "${XDG_STATE_HOME:-$HOME/.local/state}/afe-lock-devshell" --command true
    target/release/afe-lock install

# Remove the service and the menu entry; what you set up is kept
[linux]
uninstall:
    "$HOME/.local/bin/afe-lock" uninstall

# The try-out copy, "AFE lock TEST": its own service, data and menu entry, beside the app
# in use, which it does not touch
[linux]
install-test:
    cargo build --locked -p afe-lock-app
    target/debug/afe-lock install

[linux]
uninstall-test:
    "$HOME/.local/bin/afe-lock-test" uninstall

[windows]
install-test:
    cargo build --locked -p afe-lock-app
    .\target\debug\afe-lock.exe install | Out-Host

[windows]
uninstall-test:
    .\target\debug\afe-lock.exe uninstall | Out-Host

[windows]
install:
    cargo build --release --locked -p afe-lock-app
    .\target\release\afe-lock.exe install | Out-Host

[windows]
uninstall:
    .\target\release\afe-lock.exe uninstall | Out-Host

# Every screen with made-up data and this computer's apps, to click through
preview:
    cargo run --locked -p afe-lock-ui --example preview

# Every component in every state, in a window
gallery:
    cargo run --locked -p afe-lock-ui --bin gallery

# The same, as pictures in a folder, without a window
shots out="/tmp/afe-lock-shots":
    cargo run --locked -p afe-lock-ui --example shots -- {{out}}

# The Windows build from Linux: all type-checked, core and desktop tested under Wine
# (Wine cannot load the screens: it lacks icuuc.dll)
windows:
    nix develop .#windows --command cargo clippy --workspace --all-targets --locked -- -D warnings
    nix develop .#windows --command cargo test --locked -p afe-lock-core -p afe-lock-desktop

# A virtual phone for the Android tests, kept in target/; `adb emu kill` stops it
phone *args:
    nix develop .#emulator --command bash scripts/phone.sh {{args}}

# The phone app for tests: x86_64 for the virtual phone, aarch64 for real ones
android target="x86_64":
    cd crates/android && cargo tauri android build --debug --target {{target}} --apk

# The phone app to use: optimised, and nobody can read its data over USB
android-release target="aarch64":
    cd crates/android && cargo tauri android build --target {{target}} --apk

# On the running virtual phone (`just phone`): a lock is kept, also after a restart
android-e2e: android
    cargo test --locked -p afe-lock-android --test emulator -- --ignored --nocapture --test-threads=1

# The same checks on any phone: blocking, staying on, cost. Report in target/phone-check/
phone-check:
    #!/usr/bin/env bash
    set -euo pipefail
    bash scripts/guest-only.sh
    case "$(adb shell getprop ro.product.cpu.abi | tr -d '\r')" in
        arm64-v8a) just android aarch64 ;;
        *) just android x86_64 ;;
    esac
    # One at a time: they share one phone, and each reinstalls the app. The long check last:
    # it ends by putting the phone to sleep, where no screen can be checked.
    device() { cargo test --locked -p afe-lock-android --test device "$1" -- --ignored --nocapture --test-threads=1; }
    status=0
    device test_t_and || status=1
    device a_phone_blocks || status=1
    exit "$status"

# Try the app on a real phone away from your own account: `on` opens its Guest user with the test app, `off` deletes the Guest and its data
phone-guest state:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ '{{state}}' = on ]; then
        case "$(adb shell getprop ro.product.cpu.abi | tr -d '\r')" in
            arm64-v8a) just android aarch64 ;;
            *) just android x86_64 ;;
        esac
    fi
    bash scripts/phone-guest.sh '{{state}}'

# Every screen on made-up data, pictured on the plugged phone or `just phone`, dark and light
phone-shots *args:
    #!/usr/bin/env bash
    set -euo pipefail
    bash scripts/guest-only.sh
    case "$(adb shell getprop ro.product.cpu.abi | tr -d '\r')" in
        arm64-v8a) just android aarch64 ;;
        *) just android x86_64 ;;
    esac
    bash scripts/phone-shots.sh {{args}}

# The spec tool: check, index, show, context, status, next-test...
spec *args:
    node {{spec_tool}} {{args}}

spec-check:
    node {{spec_tool}} check
    node {{spec_tool}} index --check
