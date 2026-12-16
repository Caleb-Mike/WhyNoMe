#!/bin/sh
# Invoked once through pkexec, using an embedded copy in the application.
set -eu
install -d -m 0755 /etc/udev/rules.d
cat > /etc/udev/rules.d/70-whynome-keyboards.rules <<'RULE'
# WhyNoMe: current and future keyboards, scoped to the active local desktop session.
SUBSYSTEM=="input", KERNEL=="event*", ENV{ID_INPUT_KEYBOARD}=="1", TAG+="uaccess"
RULE
chmod 0644 /etc/udev/rules.d/70-whynome-keyboards.rules
udevadm control --reload-rules
udevadm trigger --action=change --subsystem-match=input --property-match=ID_INPUT_KEYBOARD=1
udevadm settle --timeout=10
