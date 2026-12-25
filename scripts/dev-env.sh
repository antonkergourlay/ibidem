# Puts Node and Rust on the PATH for development. Usage: source scripts/dev-env.sh
# They are the ones installer-mac.sh downloaded in .outils, here or in a neighbouring ibidem* or
# mbox-chat* folder (the name before version 4). Works in bash and zsh, and changes nothing when
# no such folder exists.
MC_ROOT=$(git rev-parse --show-toplevel)
while IFS= read -r MC_DIR; do
  if [ -d "$MC_DIR/.outils" ]; then
    MC_TOOLS=$(cd "$MC_DIR/.outils" && pwd)
    if [ -x "$MC_TOOLS/node/bin/node" ]; then export PATH="$MC_TOOLS/node/bin:$PATH"; fi
    if [ -d "$MC_TOOLS/cargo/bin" ]; then
      export RUSTUP_HOME="$MC_TOOLS/rustup" CARGO_HOME="$MC_TOOLS/cargo"
      export PATH="$CARGO_HOME/bin:$PATH"
    fi
    break
  fi
done <<EOF
$MC_ROOT
$(find "$MC_ROOT/.." -maxdepth 1 -type d \( -name 'ibidem*' -o -name 'mbox-chat*' \))
EOF
unset MC_ROOT MC_DIR MC_TOOLS
