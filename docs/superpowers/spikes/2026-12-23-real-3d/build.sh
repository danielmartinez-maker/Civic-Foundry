set -e; cd "$(dirname "$0")"
CARGO_TARGET_DIR=../vt cargo +1.98.0 build --release --target wasm32-unknown-unknown 2>&1 | grep -E '^error|-->|^  *\|.*\^|expected|found' | head -40 || true
test -x ../vt/debug/prism-bundle || (cd /home/user/Civic-Foundry/engine/prism && CARGO_TARGET_DIR=$OLDPWD/../vt cargo build -q -p prism-bundle --locked)
mkdir -p out; ../vt/debug/prism-bundle ../vt/wasm32-unknown-unknown/release/view3d.wasm out; ls out; tail -5 out/*.js; python3 pack.py
