# Puts Node and Rust on the PATH for development. Usage: source scripts/dev-env.sh
# They are the ones installer-mac.sh downloaded in .outils, here or in a neighbouring mbox-chat*
# folder. Works in bash and zsh, and changes nothing when both are already installed.
MC_ROOT=$(git rev-parse --show-toplevel)
for MC_DIR in "$MC_ROOT" "$MC_ROOT"/../mbox-chat*; do
  if [ -d "$MC_DIR/.outils" ]; then
    MC_TOOLS=$(cd "$MC_DIR/.outils" && pwd)
    if [ -x "$MC_TOOLS/node/bin/node" ]; then export PATH="$MC_TOOLS/node/bin:$PATH"; fi
    if [ -d "$MC_TOOLS/cargo/bin" ]; then
      export RUSTUP_HOME="$MC_TOOLS/rustup" CARGO_HOME="$MC_TOOLS/cargo"
      export PATH="$CARGO_HOME/bin:$PATH"
    fi
    break
  fi
done
unset MC_ROOT MC_DIR MC_TOOLS
