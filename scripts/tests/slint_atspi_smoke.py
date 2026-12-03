#!/usr/bin/env python3
"""Check that the Linux Slint preview exposes its initial AT-SPI tree."""

from __future__ import annotations

import os
import subprocess
import sys
import time
from collections import deque
from pathlib import Path
from typing import Iterator

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, GLib

MAX_TREE_NODES = 256
MAX_TREE_DEPTH = 16
START_DEMO_NAME = "Start synthetic demo"
END_DEMO_NAME = "End synthetic demo"
READ_SAMPLE_NAME = "Read synthetic sample again"
ACTIVE_DEMO_NAME = "SYNTHETIC DEMO — no vehicle connected"
WINDOW_TITLE = "OBDium | Slint preview"
PRIVATE_ATSPI_BUS_ENV = "OBDIUM_PRIVATE_ATSPI_BUS"
TAB_KEYSYM = 0xFF09
SPACE_KEYSYM = 0x20
REQUIRED_TEXT_NAMES = {
    "OBDium",
    "Engine speed",
    "Core: initialized, disconnected",
    "Unavailable",
}
REQUIRED_INITIAL_COMBO_NAMES = {
    "Serial port",
    "Host serial baud rate",
    "Vehicle-side OBD protocol",
}
REQUIRED_ACTIVE_COMBO_NAMES = {
    "Recorded sensor",
    "Recorded DTC category",
}


def children_of(node: object) -> Iterator[object]:
    count = node.get_child_count()
    if count < 0 or count > MAX_TREE_NODES:
        raise RuntimeError(f"AT-SPI child count outside limit: {count}")
    for index in range(count):
        child = node.get_child_at_index(index)
        if child is not None:
            yield child


def find_application(desktop: object, process_id: int) -> object | None:
    for application in children_of(desktop):
        try:
            if application.get_process_id() == process_id:
                return application
        except GLib.Error:
            continue
    return None


def accessible_tree(application: object) -> list[object]:
    pending = deque([(application, 0)])
    result: list[object] = []

    while pending:
        if len(result) + len(pending) > MAX_TREE_NODES:
            raise RuntimeError("AT-SPI tree exceeded the 256-node smoke-test limit")
        node, depth = pending.popleft()
        result.append(node)
        if depth < MAX_TREE_DEPTH:
            for child in children_of(node):
                if len(result) + len(pending) >= MAX_TREE_NODES:
                    raise RuntimeError("AT-SPI tree exceeded the 256-node smoke-test limit")
                pending.append((child, depth + 1))

    return result


def named_nodes(application: object) -> list[tuple[str, object]]:
    application.clear_cache()
    return [
        (node.get_name() or "", node)
        for node in accessible_tree(application)
    ]


def require_combo_labels(application: object, required: set[str]) -> None:
    labels = {
        name
        for name, node in named_nodes(application)
        if name and node.get_role() == Atspi.Role.COMBO_BOX
    }
    missing = required - labels
    if missing:
        raise AssertionError(f"AT-SPI combo boxes are missing labels: {sorted(missing)}")


def wait_for_name(application: object, name: str, deadline: float) -> None:
    while time.monotonic() < deadline:
        if any(current == name for current, _ in named_nodes(application)):
            return
        time.sleep(0.05)
    raise TimeoutError(f"AT-SPI name did not appear: {name}")


def wait_for_button(
    application: object,
    name: str,
    deadline: float,
    *,
    enabled: bool | None = None,
    focused: bool = False,
) -> object:
    while time.monotonic() < deadline:
        matches = [
            node
            for current, node in named_nodes(application)
            if current == name and node.get_role() == Atspi.Role.PUSH_BUTTON
        ]
        if len(matches) > 1:
            raise AssertionError(f"AT-SPI exposed duplicate buttons named {name!r}")
        if matches:
            states = matches[0].get_state_set()
            is_enabled = states.contains(Atspi.StateType.ENABLED)
            is_focused = states.contains(Atspi.StateType.FOCUSED)
            if (enabled is None or is_enabled == enabled) and (
                not focused or is_focused
            ):
                return matches[0]
        time.sleep(0.05)
    raise TimeoutError(
        f"AT-SPI button {name!r} did not reach its expected enabled/focus state"
    )


def send_keyboard_event(keysym: int) -> None:
    try:
        sent = Atspi.generate_keyboard_event(
            keysym,
            None,
            Atspi.KeySynthType.SYM,
        )
    except GLib.Error as error:
        raise RuntimeError("AT-SPI could not synthesize a keyboard event") from error
    if not sent:
        raise RuntimeError("AT-SPI did not synthesize a keyboard event")


def stop_process(process: subprocess.Popen[bytes]) -> None:
    if process.poll() is not None:
        return
    process.terminate()
    try:
        process.wait(timeout=2)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait(timeout=2)


def wait_for_window(process: subprocess.Popen[bytes], deadline: float) -> None:
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError(
                f"Slint preview exited before showing its window: {process.returncode}"
            )
        try:
            result = subprocess.run(
                ["xwininfo", "-root", "-tree"],
                check=False,
                capture_output=True,
                text=True,
                timeout=1,
            )
        except subprocess.TimeoutExpired as error:
            raise RuntimeError("X11 window query timed out") from error
        if result.returncode != 0:
            raise RuntimeError(f"X11 window query failed: {result.stderr.strip()}")
        if f'"{WINDOW_TITLE}"' in result.stdout:
            return
        time.sleep(0.1)
    raise TimeoutError("Slint preview window did not appear")


def enable_atspi_for_smoke() -> None:
    if os.environ.get(PRIVATE_ATSPI_BUS_ENV) != "1":
        raise RuntimeError(
            "refusing to enable AT-SPI outside the private smoke-test bus"
        )

    try:
        # AccessKit lazily registers its tree when AT-SPI IsEnabled changes.
        subprocess.run(
            [
                "busctl",
                "--user",
                "set-property",
                "org.a11y.Bus",
                "/org/a11y/bus",
                "org.a11y.Status",
                "IsEnabled",
                "b",
                "true",
            ],
            check=True,
            timeout=5,
        )
    except (subprocess.CalledProcessError, subprocess.TimeoutExpired) as error:
        raise RuntimeError("could not enable AT-SPI for smoke test") from error


def run(executable: Path) -> int:
    if not executable.is_file():
        raise FileNotFoundError(f"Slint preview executable not found: {executable}")

    environment = os.environ.copy()
    environment.pop("NO_AT_BRIDGE", None)

    Atspi.init()
    desktop = Atspi.get_desktop(0)
    process = subprocess.Popen([str(executable)], env=environment)
    deadline = time.monotonic() + 20

    try:
        # Let Slint initialize its native adapter before enabling AT-SPI.
        wait_for_window(process, deadline)
        enable_atspi_for_smoke()

        application = None
        while time.monotonic() < deadline:
            if process.poll() is not None:
                raise RuntimeError(
                    f"Slint preview exited before AT-SPI registration: {process.returncode}"
                )
            application = find_application(desktop, process.pid)
            if application is not None:
                break
            time.sleep(0.1)

        if application is None:
            raise TimeoutError("Slint preview did not register on the AT-SPI bus")

        named = named_nodes(application)
        names = {name for name, _ in named if name}
        missing_names = REQUIRED_TEXT_NAMES - names
        if missing_names:
            raise AssertionError(f"AT-SPI tree is missing text names: {sorted(missing_names)}")

        buttons = [
            (name, node)
            for name, node in named
            if node.get_role() == Atspi.Role.PUSH_BUTTON
        ]
        start = [node for name, node in buttons if name == START_DEMO_NAME]
        sample = [node for name, node in buttons if name == READ_SAMPLE_NAME]
        if len(start) != 1 or len(sample) != 1:
            raise AssertionError(
                "AT-SPI tree must expose one start button and one sample button; "
                f"found {len(start)} and {len(sample)}"
            )
        if not start[0].get_state_set().contains(Atspi.StateType.ENABLED):
            raise AssertionError("Start synthetic demo is not exposed as enabled")
        if sample[0].get_state_set().contains(Atspi.StateType.ENABLED):
            raise AssertionError("Read synthetic sample again must start disabled")

        require_combo_labels(application, REQUIRED_INITIAL_COMBO_NAMES)
        if not start[0].get_component_iface().grab_focus():
            raise AssertionError("Could not focus the synthetic demo button")
        wait_for_button(
            application,
            START_DEMO_NAME,
            deadline,
            enabled=True,
            focused=True,
        )
        send_keyboard_event(SPACE_KEYSYM)
        wait_for_name(application, ACTIVE_DEMO_NAME, deadline)
        wait_for_button(
            application,
            END_DEMO_NAME,
            deadline,
            enabled=True,
            focused=True,
        )
        require_combo_labels(application, REQUIRED_ACTIVE_COMBO_NAMES)
        wait_for_button(
            application,
            READ_SAMPLE_NAME,
            deadline,
            enabled=True,
        )
        send_keyboard_event(TAB_KEYSYM)
        wait_for_button(
            application,
            READ_SAMPLE_NAME,
            deadline,
            enabled=True,
            focused=True,
        )

        print(
            "AT-SPI smoke passed: labelled controls, synthetic Space activation, "
            "and Tab focus navigation"
        )
        return 0
    finally:
        stop_process(process)


def main() -> int:
    if len(sys.argv) != 2:
        print(f"usage: {Path(sys.argv[0]).name} SLINT_PREVIEW_EXECUTABLE", file=sys.stderr)
        return 2
    try:
        return run(Path(sys.argv[1]).resolve())
    except (AssertionError, FileNotFoundError, RuntimeError, TimeoutError, GLib.Error) as error:
        print(f"AT-SPI smoke failed: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
