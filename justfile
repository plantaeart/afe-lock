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

# The spec tool: check, index, show, context, status, next-test...
spec *args:
    node {{spec_tool}} {{args}}

spec-check:
    node {{spec_tool}} check
    node {{spec_tool}} index --check
