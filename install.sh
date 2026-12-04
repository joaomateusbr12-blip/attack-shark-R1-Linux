#!/usr/bin/env bash
set -euo pipefail

REPO="joaomateusbr12-blip/attack-shark-R1-Linux"
ASSET_NAME="attack-shark-r1-linux-x86_64.tar.gz"
RELEASE_URL="https://github.com/${REPO}/releases/latest/download/${ASSET_NAME}"
RAW_BASE="https://raw.githubusercontent.com/${REPO}/main"

SYSTEM_INSTALL=0
INSTALL_UDEV=1
FROM_SOURCE=0

usage() {
  cat <<EOF
Usage: $(basename "$0") [OPTIONS]

Install Attack Shark R1 CLI (attack-shark-r1), GUI (attack-shark-r1-gui),
desktop launcher, and udev permissions.

Options:
  --system       Install binaries to /usr/local/bin and .desktop to /usr/local/share/applications
                 (default: ~/.local/bin and ~/.local/share/applications)
  --no-udev      Skip installing /etc/udev/rules.d/70-attack-shark-r1.rules
  --from-source  Build binaries from source with cargo instead of downloading prebuilt binaries
  -h, --help     Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --system) SYSTEM_INSTALL=1; shift ;;
    --no-udev) INSTALL_UDEV=0; shift ;;
    --from-source) FROM_SOURCE=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown option: $1" >&2; usage; exit 1 ;;
  esac
done

ARCH="$(uname -m)"
if [[ "${ARCH}" != "x86_64" && "${FROM_SOURCE}" -eq 0 ]]; then
  echo "Prebuilt binaries are only published for x86_64 (detected: ${ARCH}). Switching to --from-source."
  FROM_SOURCE=1
fi

SCRIPT_DIR=""
if [[ -n "${BASH_SOURCE[0]:-}" && -f "${BASH_SOURCE[0]}" ]]; then
  SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
fi

TMP_DIR=""
cleanup() {
  if [[ -n "${TMP_DIR}" && -d "${TMP_DIR}" ]]; then
    rm -rf "${TMP_DIR}"
  fi
}
trap cleanup EXIT

BIN_CLI=""
BIN_GUI=""
UDEV_FILE=""
DESKTOP_FILE=""

if [[ "${FROM_SOURCE}" -eq 1 ]]; then
  if ! command -v cargo >/dev/null 2>&1; then
    echo "Error: cargo is required for --from-source. Install Rust from https://rustup.rs" >&2
    exit 1
  fi
  if [[ -n "${SCRIPT_DIR}" && -f "${SCRIPT_DIR}/Cargo.toml" ]]; then
    SRC_DIR="${SCRIPT_DIR}"
  else
    TMP_DIR="$(mktemp -d)"
    echo "Cloning ${REPO}..."
    git clone --depth 1 "https://github.com/${REPO}.git" "${TMP_DIR}/repo"
    SRC_DIR="${TMP_DIR}/repo"
  fi
  echo "Building release binaries..."
  (cd "${SRC_DIR}" && cargo build --workspace --release)
  BIN_CLI="${SRC_DIR}/target/release/attack-shark-r1"
  BIN_GUI="${SRC_DIR}/target/release/attack-shark-r1-gui"
  UDEV_FILE="${SRC_DIR}/udev/70-attack-shark-r1.rules"
  DESKTOP_FILE="${SRC_DIR}/packaging/attack-shark-r1.desktop"
elif [[ -n "${SCRIPT_DIR}" && -x "${SCRIPT_DIR}/attack-shark-r1" && -x "${SCRIPT_DIR}/attack-shark-r1-gui" ]]; then
  # Running from extracted release tarball
  BIN_CLI="${SCRIPT_DIR}/attack-shark-r1"
  BIN_GUI="${SCRIPT_DIR}/attack-shark-r1-gui"
  UDEV_FILE="${SCRIPT_DIR}/udev/70-attack-shark-r1.rules"
  DESKTOP_FILE="${SCRIPT_DIR}/packaging/attack-shark-r1.desktop"
elif [[ -n "${SCRIPT_DIR}" && -x "${SCRIPT_DIR}/target/release/attack-shark-r1" && -x "${SCRIPT_DIR}/target/release/attack-shark-r1-gui" ]]; then
  # Running from a locally built git checkout
  BIN_CLI="${SCRIPT_DIR}/target/release/attack-shark-r1"
  BIN_GUI="${SCRIPT_DIR}/target/release/attack-shark-r1-gui"
  UDEV_FILE="${SCRIPT_DIR}/udev/70-attack-shark-r1.rules"
  DESKTOP_FILE="${SCRIPT_DIR}/packaging/attack-shark-r1.desktop"
else
  # Download latest prebuilt release tarball
  TMP_DIR="$(mktemp -d)"
  echo "Downloading latest release from ${RELEASE_URL}..."
  if ! curl -fsSL "${RELEASE_URL}" -o "${TMP_DIR}/${ASSET_NAME}"; then
    echo "Error: failed to download prebuilt release. You can retry with --from-source." >&2
    exit 1
  fi
  tar -xzf "${TMP_DIR}/${ASSET_NAME}" -C "${TMP_DIR}"
  BIN_CLI="${TMP_DIR}/attack-shark-r1"
  BIN_GUI="${TMP_DIR}/attack-shark-r1-gui"
  UDEV_FILE="${TMP_DIR}/udev/70-attack-shark-r1.rules"
  DESKTOP_FILE="${TMP_DIR}/packaging/attack-shark-r1.desktop"
fi

if [[ "${SYSTEM_INSTALL}" -eq 1 ]]; then
  BIN_DIR="/usr/local/bin"
  APP_DIR="/usr/local/share/applications"
  echo "Installing binaries to ${BIN_DIR} (requires root)..."
  sudo install -Dm755 "${BIN_CLI}" "${BIN_DIR}/attack-shark-r1"
  sudo install -Dm755 "${BIN_GUI}" "${BIN_DIR}/attack-shark-r1-gui"
  sudo install -Dm644 "${DESKTOP_FILE}" "${APP_DIR}/attack-shark-r1.desktop"
else
  BIN_DIR="${HOME}/.local/bin"
  APP_DIR="${HOME}/.local/share/applications"
  echo "Installing binaries to ${BIN_DIR}..."
  install -Dm755 "${BIN_CLI}" "${BIN_DIR}/attack-shark-r1"
  install -Dm755 "${BIN_GUI}" "${BIN_DIR}/attack-shark-r1-gui"
  install -Dm644 "${DESKTOP_FILE}" "${APP_DIR}/attack-shark-r1.desktop"
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${APP_DIR}" >/dev/null 2>&1 || true
fi

if [[ "${INSTALL_UDEV}" -eq 1 ]]; then
  if [[ ! -f "${UDEV_FILE}" ]]; then
    TMP_DIR="${TMP_DIR:-$(mktemp -d)}"
    UDEV_FILE="${TMP_DIR}/70-attack-shark-r1.rules"
    curl -fsSL "${RAW_BASE}/udev/70-attack-shark-r1.rules" -o "${UDEV_FILE}"
  fi
  echo "Installing udev rule to /etc/udev/rules.d/70-attack-shark-r1.rules (requires root)..."
  if sudo install -Dm644 "${UDEV_FILE}" /etc/udev/rules.d/70-attack-shark-r1.rules; then
    sudo udevadm control --reload-rules
    sudo udevadm trigger --subsystem-match=hidraw --subsystem-match=usb
  else
    echo "Warning: could not install udev rule automatically. Run manually:" >&2
    echo "  sudo install -Dm644 udev/70-attack-shark-r1.rules /etc/udev/rules.d/70-attack-shark-r1.rules" >&2
    echo "  sudo udevadm control --reload-rules && sudo udevadm trigger --subsystem-match=hidraw --subsystem-match=usb" >&2
  fi
fi

echo
echo "Installation complete!"
echo "  CLI: ${BIN_DIR}/attack-shark-r1"
echo "  GUI: ${BIN_DIR}/attack-shark-r1-gui"
echo "  Desktop entry: ${APP_DIR}/attack-shark-r1.desktop"

if [[ ":${PATH}:" != *":${BIN_DIR}:"* ]]; then
  echo
  echo "Note: ${BIN_DIR} is not in your PATH. Add this to your shell profile (~/.bashrc or ~/.zshrc):"
  echo "  export PATH=\"${BIN_DIR}:\$PATH\""
fi
