#!/usr/bin/env bash
set -euo pipefail

REMOVE_UDEV=1
for arg in "$@"; do
  case "$arg" in
    --keep-udev) REMOVE_UDEV=0 ;;
    -h|--help)
      echo "Usage: $(basename "$0") [--keep-udev]"
      exit 0
      ;;
    *) echo "Unknown option: $arg" >&2; exit 1 ;;
  esac
done

rm -f "${HOME}/.local/bin/attack-shark-r1" \
      "${HOME}/.local/bin/attack-shark-r1-gui" \
      "${HOME}/.local/share/applications/attack-shark-r1.desktop"

if [[ -f /usr/local/bin/attack-shark-r1 || -f /usr/local/bin/attack-shark-r1-gui || -f /usr/local/share/applications/attack-shark-r1.desktop ]]; then
  sudo rm -f /usr/local/bin/attack-shark-r1 \
             /usr/local/bin/attack-shark-r1-gui \
             /usr/local/share/applications/attack-shark-r1.desktop
fi

if [[ "${REMOVE_UDEV}" -eq 1 && -f /etc/udev/rules.d/70-attack-shark-r1.rules ]]; then
  echo "Removing /etc/udev/rules.d/70-attack-shark-r1.rules (requires root)..."
  sudo rm -f /etc/udev/rules.d/70-attack-shark-r1.rules
  sudo udevadm control --reload-rules
  sudo udevadm trigger --subsystem-match=hidraw --subsystem-match=usb
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${HOME}/.local/share/applications" >/dev/null 2>&1 || true
fi

echo "Attack Shark R1 uninstalled."
