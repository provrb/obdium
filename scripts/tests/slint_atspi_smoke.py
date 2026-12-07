#!/usr/bin/env python3
"""Check the Linux Slint preview's AT-SPI tree and keyboard flow."""

from __future__ import annotations

import os
import re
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
READ_SAMPLE_NAME = "Read synthetic sample again"
WINDOW_TITLE = "OBDium | Slint preview"
PRIVATE_ATSPI_BUS_ENV = "OBDIUM_PRIVATE_ATSPI_BUS"
INTERACTION_TIMEOUT_SECONDS = 8
SAMPLE_TEXT = "1726 rpm (synthetic)"
STALE_TEXT = "Stale sample — request again"
# PreviewSession marks a sample stale after 5 s; allow scheduling slack.
STALE_TIMEOUT_SECONDS = 12
REQUIRED_TEXT_NAMES = {
    "OBDium",
    "Engine speed",
    "Core: initialized, disconnected",
    "Unavailable",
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


def stop_process(process: subprocess.Popen[bytes]) -> None:
    if process.poll() is not None:
        return
    process.terminate()
    try:
        process.wait(timeout=2)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait(timeout=2)


def wait_for_window(process: subprocess.Popen[bytes], deadline: float) -> str:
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
        matches = []
        for line in result.stdout.splitlines():
            if WINDOW_TITLE not in line:
                continue
            match = re.match(r"^\s*(0x[0-9a-fA-F]+)\s+\"", line)
            if match is not None:
                matches.append(match.group(1))
        if len(matches) == 1:
            return matches[0]
        if len(matches) > 1:
            raise RuntimeError("multiple Slint preview windows matched the title")
        time.sleep(0.1)
    raise TimeoutError("Slint preview window did not appear")


def run_xdotool(*arguments: str) -> None:
    try:
        subprocess.run(
            ["xdotool", *arguments],
            check=True,
            capture_output=True,
            text=True,
            timeout=3,
        )
    except (
        FileNotFoundError,
        subprocess.CalledProcessError,
        subprocess.TimeoutExpired,
    ) as error:
        raise RuntimeError("synthetic keyboard input failed") from error


def wait_for_button_state(
    application: object,
    name: str,
    expected_state: Atspi.StateType,
    state_description: str,
    deadline: float,
) -> object:
    while time.monotonic() < deadline:
        matches = [
            node
            for node in accessible_tree(application)
            if node.get_role() == Atspi.Role.PUSH_BUTTON and node.get_name() == name
        ]
        if len(matches) != 1:
            raise AssertionError(
                f"AT-SPI tree must expose one {name!r} button; found {len(matches)}"
            )
        if matches[0].get_state_set().contains(expected_state):
            return matches[0]
        time.sleep(0.05)
    raise TimeoutError(f"{state_description} did not reach {name!r}")


def wait_for_accessible_name(application: object, name: str, deadline: float) -> None:
    while time.monotonic() < deadline:
        if name in accessible_names(application):
            return
        time.sleep(0.05)
    raise TimeoutError(f"AT-SPI tree did not expose {name!r}")


def accessible_names(application: object) -> set[str]:
    return {node.get_name() or "" for node in accessible_tree(application)}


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
        window_id = wait_for_window(process, deadline)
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

        nodes = accessible_tree(application)
        named_nodes = [(node.get_name() or "", node) for node in nodes]
        names = {name for name, _ in named_nodes if name}
        missing_names = REQUIRED_TEXT_NAMES - names
        if missing_names:
            raise AssertionError(f"AT-SPI tree is missing text names: {sorted(missing_names)}")

        buttons = [
            (name, node)
            for name, node in named_nodes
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

        interaction_deadline = time.monotonic() + INTERACTION_TIMEOUT_SECONDS
        run_xdotool("windowfocus", "--sync", window_id)
        run_xdotool("key", "--clearmodifiers", "Tab")
        wait_for_button_state(
            application,
            START_DEMO_NAME,
            Atspi.StateType.FOCUSED,
            "keyboard focus",
            interaction_deadline,
        )
        run_xdotool("key", "--clearmodifiers", "Return")
        wait_for_accessible_name(application, "End synthetic demo", interaction_deadline)

        wait_for_button_state(
            application,
            READ_SAMPLE_NAME,
            Atspi.StateType.ENABLED,
            "enabled",
            interaction_deadline,
        )
        run_xdotool("key", "--clearmodifiers", "Tab")
        focused_sample = wait_for_button_state(
            application,
            READ_SAMPLE_NAME,
            Atspi.StateType.FOCUSED,
            "keyboard focus",
            interaction_deadline,
        )
        if not focused_sample.get_state_set().contains(Atspi.StateType.ENABLED):
            raise AssertionError("focused synthetic sample button is not enabled")
        # Starting the demo already published a sample, so seeing it again
        # would not prove the second activation. Wait until that sample is
        # stale: only a new request can bring the sample text back.
        wait_for_accessible_name(
            application, STALE_TEXT, time.monotonic() + STALE_TIMEOUT_SECONDS
        )
        if SAMPLE_TEXT in accessible_names(application):
            raise AssertionError("stale state still exposes the previous sample")
        run_xdotool("key", "--clearmodifiers", "Return")
        wait_for_accessible_name(
            application, SAMPLE_TEXT, time.monotonic() + INTERACTION_TIMEOUT_SECONDS
        )

        print(
            "AT-SPI smoke passed: initial names/states and Tab/Enter activation "
            f"({len(nodes)} accessible nodes)"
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
