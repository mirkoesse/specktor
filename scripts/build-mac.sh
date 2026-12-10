#!/bin/bash
# Compila Specktor sul tuo Mac e crea il .dmg (universale: Apple Silicon + Intel).
# Uso: apri il Terminale nella cartella del progetto e lancia  bash scripts/build-mac.sh
set -euo pipefail
cd "$(dirname "$0")/.."

if ! xcode-select -p >/dev/null 2>&1; then
  echo "Servono gli strumenti per sviluppatori di Apple. Si apre l'installazione:"
  echo "al termine rilancia questo script."
  xcode-select --install || true
  exit 1
fi

if ! command -v cargo >/dev/null 2>&1; then
  echo "Installo Rust (una volta sola)…"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
  source "$HOME/.cargo/env"
fi

rustup target add aarch64-apple-darwin x86_64-apple-darwin

if ! cargo tauri --version >/dev/null 2>&1; then
  echo "Installo la CLI di Tauri (una volta sola, qualche minuto)…"
  cargo install tauri-cli --version "^2" --locked
fi

cd app
cargo tauri build --target universal-apple-darwin

DMG_DIR="src-tauri/target/universal-apple-darwin/release/bundle/dmg"
echo
echo "Fatto! Il .dmg è in: app/$DMG_DIR"
open "$DMG_DIR"
