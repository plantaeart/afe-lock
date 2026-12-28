# Every recipe runs in the Nix dev shell (`direnv allow`, or `nix develop`).
spec_tool := ".agents/skills/afe-spec/scripts/spec.ts"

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

# afe-lock itself: `just try --list`, `just try <app id> --minutes 2` (Linux)
try *args:
    cargo run --locked -p afe-lock-app -- {{args}}

# Every screen with made-up data and this computer's apps, to click through
preview:
    cargo run --locked -p afe-lock-ui --example preview

# Every component in every state, in a window
gallery:
    cargo run --locked -p afe-lock-ui --bin gallery

# The same, as pictures in a folder, without a window
shots out="/tmp/afe-lock-shots":
    cargo run --locked -p afe-lock-ui --example shots -- {{out}}

# The spec tool: check, index, show, context, status, next-test...
spec *args:
    node {{spec_tool}} {{args}}

spec-check:
    node {{spec_tool}} check
    node {{spec_tool}} index --check
