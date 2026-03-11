from __future__ import annotations

import json
import os
import stat
import sys
from dataclasses import asdict
from pathlib import Path
from typing import List

import paramiko
from PyQt6.QtCore import QDir, QThread, QTimer, Qt, pyqtSignal
from PyQt6.QtGui import QAction, QTextCursor
from PyQt6.QtWidgets import (
    QApplication,
    QComboBox,
    QDialog,
    QDialogButtonBox,
    QFileDialog,
    QFormLayout,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QListWidget,
    QMainWindow,
    QMessageBox,
    QPushButton,
    QPlainTextEdit,
    QInputDialog,
    QLineEdit as QtLineEdit,
    QSplitter,
    QStackedWidget,
    QToolButton,
    QVBoxLayout,
    QWidget,
)

from ffi_terminal import (
    SshProfile,
    TERMINAL_EVENT_NONE,
    TERMINAL_EVENT_EOF,
    TERMINAL_EVENT_REDRAW,
    TerminalFfiClient,
)


PROFILE_PATH = Path.home() / ".config" / "myxterm" / "profiles.json"
DEFAULT_LIB_PATH = Path("/home/andres/MyXterm/terminal-stack/target/release/libterminal_ffi.so")


class ProfileStore:
    def __init__(self, path: Path = PROFILE_PATH) -> None:
        self.path = path
        self.path.parent.mkdir(parents=True, exist_ok=True)

    def load(self) -> List[SshProfile]:
        if not self.path.exists():
            return []
        try:
            data = json.loads(self.path.read_text(encoding="utf-8"))
            return [SshProfile(**item) for item in data]
        except Exception:
            return []

    def save(self, profiles: List[SshProfile]) -> None:
        self.path.write_text(json.dumps([asdict(p) for p in profiles], indent=2), encoding="utf-8")


class ProfileEditDialog(QDialog):
    def __init__(self, parent: QWidget | None = None, profile: SshProfile | None = None) -> None:
        super().__init__(parent)
        self.setWindowTitle("Profile")

        self.name_input = QLineEdit(profile.name if profile else "")
        self.target_input = QLineEdit(profile.target if profile else "")
        self.port_input = QLineEdit(str(profile.port if profile else 22))
        self.password_auth_input = QComboBox()
        self.password_auth_input.addItems(["False", "True"])
        if profile and profile.password_auth:
            self.password_auth_input.setCurrentText("True")
        self.identity_input = QLineEdit(profile.identity_file if profile else "")
        self.identity_input.setPlaceholderText("e.g. /home/andres/.ssh/id_ed25519 (press Enter to apply)")
        self.identity_input.returnPressed.connect(self._apply_identity_path)
        browse_button = QPushButton("Browse")
        browse_button.clicked.connect(self._pick_identity)

        identity_row = QHBoxLayout()
        identity_row.addWidget(self.identity_input)
        identity_row.addWidget(browse_button)

        form = QFormLayout()
        form.addRow("Name", self.name_input)
        form.addRow("Target (user@host)", self.target_input)
        form.addRow("Port", self.port_input)
        form.addRow("Password Auth", self.password_auth_input)

        identity_widget = QWidget()
        identity_widget.setLayout(identity_row)
        form.addRow("Identity File", identity_widget)

        buttons = QDialogButtonBox(QDialogButtonBox.StandardButton.Ok | QDialogButtonBox.StandardButton.Cancel)
        buttons.accepted.connect(self.accept)
        buttons.rejected.connect(self.reject)

        layout = QVBoxLayout()
        layout.addLayout(form)
        layout.addWidget(buttons)
        self.setLayout(layout)

    def _pick_identity(self) -> None:
        dialog = QFileDialog(self, "Select SSH Identity File")
        dialog.setOption(QFileDialog.Option.DontUseNativeDialog, True)
        dialog.setFileMode(QFileDialog.FileMode.ExistingFile)
        dialog.setViewMode(QFileDialog.ViewMode.Detail)
        dialog.setNameFilter("All Files (*)")
        dialog.setDirectory(str(Path.home()))
        dialog.setFilter(
            QDir.Filter.AllEntries
            | QDir.Filter.AllDirs
            | QDir.Filter.Files
            | QDir.Filter.Hidden
            | QDir.Filter.System
            | QDir.Filter.NoDotAndDotDot
        )
        if dialog.exec() == QDialog.DialogCode.Accepted:
            selected = dialog.selectedFiles()
            if selected:
                self.identity_input.setText(selected[0])

    def _apply_identity_path(self) -> None:
        candidate = self.identity_input.text().strip()
        if not candidate:
            return
        p = Path(candidate).expanduser()
        if p.exists():
            self.identity_input.setText(str(p))
            return
        QMessageBox.warning(self, "Invalid Path", f"Path not found:\n{candidate}")

    def to_profile(self) -> SshProfile:
        return SshProfile(
            name=self.name_input.text().strip(),
            target=self.target_input.text().strip(),
            port=int(self.port_input.text().strip() or "22"),
            password_auth=self.password_auth_input.currentText() == "True",
            identity_file=self.identity_input.text().strip(),
        )


class ProfileManagerDialog(QDialog):
    def __init__(self, profiles: List[SshProfile], parent: QWidget | None = None) -> None:
        super().__init__(parent)
        self.setWindowTitle("Manage Profiles")
        self.profiles = profiles.copy()

        self.list_widget = QListWidget()
        self._refresh_list()

        add_btn = QPushButton("Add")
        edit_btn = QPushButton("Edit")
        del_btn = QPushButton("Delete")
        add_btn.clicked.connect(self._add)
        edit_btn.clicked.connect(self._edit)
        del_btn.clicked.connect(self._delete)

        top = QHBoxLayout()
        top.addWidget(add_btn)
        top.addWidget(edit_btn)
        top.addWidget(del_btn)

        buttons = QDialogButtonBox(QDialogButtonBox.StandardButton.Ok | QDialogButtonBox.StandardButton.Cancel)
        buttons.accepted.connect(self.accept)
        buttons.rejected.connect(self.reject)

        layout = QVBoxLayout()
        layout.addLayout(top)
        layout.addWidget(self.list_widget)
        layout.addWidget(buttons)
        self.setLayout(layout)

    def _refresh_list(self) -> None:
        self.list_widget.clear()
        for profile in self.profiles:
            self.list_widget.addItem(f"{profile.name}  [{profile.target}:{profile.port}]")

    def _selected_index(self) -> int:
        return self.list_widget.currentRow()

    def _add(self) -> None:
        dialog = ProfileEditDialog(self)
        if dialog.exec() == QDialog.DialogCode.Accepted:
            profile = dialog.to_profile()
            if not profile.name or not profile.target:
                QMessageBox.warning(self, "Invalid Profile", "Name and target are required.")
                return
            self.profiles.append(profile)
            self._refresh_list()

    def _edit(self) -> None:
        idx = self._selected_index()
        if idx < 0:
            return
        dialog = ProfileEditDialog(self, self.profiles[idx])
        if dialog.exec() == QDialog.DialogCode.Accepted:
            profile = dialog.to_profile()
            if not profile.name or not profile.target:
                QMessageBox.warning(self, "Invalid Profile", "Name and target are required.")
                return
            self.profiles[idx] = profile
            self._refresh_list()

    def _delete(self) -> None:
        idx = self._selected_index()
        if idx < 0:
            return
        self.profiles.pop(idx)
        self._refresh_list()


class RemoteBrowserWorker(QThread):
    completed = pyqtSignal(list, str)
    failed = pyqtSignal(str)

    def __init__(self, profile: SshProfile, password: str | None = None) -> None:
        super().__init__()
        self.profile = profile
        self.password = password

    def run(self) -> None:
        try:
            if "@" not in self.profile.target:
                raise ValueError("Profile target must be in format user@host")
            username, host = self.profile.target.split("@", 1)
            if not username or not host:
                raise ValueError("Profile target must be in format user@host")

            ssh = paramiko.SSHClient()
            ssh.set_missing_host_key_policy(paramiko.AutoAddPolicy())

            connect_args = {
                "hostname": host,
                "port": self.profile.port,
                "username": username,
                "timeout": 8,
                "allow_agent": True,
                "look_for_keys": True,
            }

            if self.profile.identity_file:
                connect_args["key_filename"] = self.profile.identity_file

            if self.password is not None:
                connect_args["password"] = self.password

            ssh.connect(**connect_args)
            sftp = ssh.open_sftp()
            cwd = sftp.normalize(".")
            attrs = sftp.listdir_attr(".")

            entries = []
            for attr in attrs:
                is_dir = stat.S_ISDIR(attr.st_mode)
                entries.append(
                    {
                        "name": attr.filename,
                        "is_dir": is_dir,
                        "size": int(attr.st_size),
                    }
                )
            entries.sort(key=lambda e: (not e["is_dir"], e["name"].lower()))

            sftp.close()
            ssh.close()
            self.completed.emit(entries, cwd)
        except Exception as exc:
            self.failed.emit(str(exc))


class MainWindow(QMainWindow):
    def __init__(self) -> None:
        super().__init__()
        self.setWindowTitle("MyXterm M10 Scaffold")
        self.resize(1400, 900)

        self.store = ProfileStore()
        self.profiles: List[SshProfile] = self.store.load()
        self.ffi: TerminalFfiClient | None = None
        self.remote_worker: RemoteBrowserWorker | None = None

        self._build_menu()
        self._apply_splitter_style()
        self._build_ui()
        self._load_profiles_to_combo()

        self.poll_timer = QTimer(self)
        self.poll_timer.setInterval(50)
        self.poll_timer.timeout.connect(self._poll_terminal)

    def _build_menu(self) -> None:
        profiles_menu = self.menuBar().addMenu("Profiles")
        manage_action = QAction("Manage Profiles", self)
        manage_action.triggered.connect(self._open_profile_manager)
        profiles_menu.addAction(manage_action)

    def _build_ui(self) -> None:
        root_split = QSplitter(Qt.Orientation.Horizontal)
        root_split.setObjectName("root_splitter")
        root_split.setChildrenCollapsible(False)
        root_split.setHandleWidth(8)

        left_panel = self._build_remote_browser_panel()
        root_split.addWidget(left_panel)

        right_split = QSplitter(Qt.Orientation.Vertical)
        right_split.setObjectName("right_splitter")
        right_split.setChildrenCollapsible(False)
        right_split.setHandleWidth(8)
        right_split.addWidget(self._build_terminal_panel())
        right_split.addWidget(self._build_transfer_panel())
        right_split.setSizes([620, 280])

        root_split.addWidget(right_split)
        root_split.setSizes([320, 1080])
        self.setCentralWidget(root_split)

    def _build_remote_browser_panel(self) -> QWidget:
        panel = QWidget()
        panel.setObjectName("remote_panel")
        layout = QVBoxLayout(panel)
        layout.setContentsMargins(10, 10, 10, 10)
        layout.setSpacing(8)

        header = QHBoxLayout()
        title = QLabel("Remote Browser")
        title.setStyleSheet("font-weight: 600;")

        self.refresh_remote_btn = QToolButton()
        self.refresh_remote_btn.setText("Refresh")
        self.refresh_remote_btn.clicked.connect(self._refresh_remote_browser)

        header.addWidget(title)
        header.addStretch(1)
        header.addWidget(self.refresh_remote_btn)

        self.remote_list = QListWidget()
        self.remote_list.addItem("No data yet. Press Refresh.")
        self.remote_status = QLabel("Manual refresh only.")

        layout.addLayout(header)
        layout.addWidget(self.remote_list)
        layout.addWidget(self.remote_status)
        return panel

    def _build_terminal_panel(self) -> QWidget:
        panel = QWidget()
        panel.setObjectName("terminal_panel")
        layout = QVBoxLayout(panel)
        layout.setContentsMargins(10, 10, 10, 10)
        layout.setSpacing(8)

        top_bar = QHBoxLayout()
        self.profile_combo = QComboBox()
        self.profile_combo.setMinimumWidth(300)

        self.connect_btn = QPushButton("Connect")
        self.connect_btn.clicked.connect(self._connect_terminal)

        self.disconnect_btn = QPushButton("Disconnect")
        self.disconnect_btn.clicked.connect(self._disconnect_terminal)
        self.disconnect_btn.setEnabled(False)

        top_bar.addWidget(QLabel("Profile"))
        top_bar.addWidget(self.profile_combo)
        top_bar.addWidget(self.connect_btn)
        top_bar.addWidget(self.disconnect_btn)
        top_bar.addStretch(1)

        self.terminal_stack = QStackedWidget()

        welcome = QPlainTextEdit()
        welcome.setReadOnly(True)
        welcome.setPlainText(
            "Welcome to MyXterm\n\n"
            "Quick How to:\n"
            "1. Create profiles from the Profiles menu.\n"
            "2. Select a profile and click Connect.\n"
            "3. Type commands in the input box and press Enter.\n"
            "4. Use Disconnect to close the session.\n"
        )

        terminal_view = QWidget()
        terminal_layout = QVBoxLayout(terminal_view)

        self.terminal_output = QPlainTextEdit()
        self.terminal_output.setReadOnly(True)
        self.terminal_output.setLineWrapMode(QPlainTextEdit.LineWrapMode.NoWrap)

        input_row = QHBoxLayout()
        self.command_input = QLineEdit()
        self.command_input.setPlaceholderText("Type command and press Enter...")
        self.command_input.returnPressed.connect(self._send_command)
        send_btn = QPushButton("Send")
        send_btn.clicked.connect(self._send_command)
        input_row.addWidget(self.command_input)
        input_row.addWidget(send_btn)

        terminal_layout.addWidget(self.terminal_output)
        terminal_layout.addLayout(input_row)

        self.terminal_stack.addWidget(welcome)
        self.terminal_stack.addWidget(terminal_view)
        self.terminal_stack.setCurrentIndex(0)

        layout.addLayout(top_bar)
        layout.addWidget(self.terminal_stack)
        return panel

    def _build_transfer_panel(self) -> QWidget:
        panel = QWidget()
        panel.setObjectName("transfer_panel")
        layout = QVBoxLayout(panel)
        layout.setContentsMargins(10, 10, 10, 10)
        layout.setSpacing(8)
        label = QLabel("File Transfers")
        label.setStyleSheet("font-weight: 600;")

        split = QSplitter(Qt.Orientation.Horizontal)
        split.setObjectName("transfer_splitter")
        split.setChildrenCollapsible(False)
        split.setHandleWidth(8)
        left = self._make_transfer_subpanel("Local Pane")
        right = self._make_transfer_subpanel("Remote Pane")
        split.addWidget(left)
        split.addWidget(right)
        split.setSizes([1, 1])

        layout.addWidget(label)
        layout.addWidget(split)
        return panel

    def _make_transfer_subpanel(self, title: str) -> QWidget:
        panel = QWidget()
        panel.setObjectName("transfer_card")
        layout = QVBoxLayout(panel)
        layout.setContentsMargins(10, 10, 10, 10)
        layout.setSpacing(6)
        layout.addWidget(QLabel(title))
        widget = QListWidget()
        widget.addItem("Scaffold ready for transfer backend wiring")
        layout.addWidget(widget)
        return panel

    def _open_profile_manager(self) -> None:
        dialog = ProfileManagerDialog(self.profiles, self)
        if dialog.exec() == QDialog.DialogCode.Accepted:
            self.profiles = dialog.profiles
            self.store.save(self.profiles)
            self._load_profiles_to_combo()

    def _load_profiles_to_combo(self) -> None:
        self.profile_combo.clear()
        for p in self.profiles:
            self.profile_combo.addItem(p.name)

    def _selected_profile(self) -> SshProfile | None:
        idx = self.profile_combo.currentIndex()
        if idx < 0 or idx >= len(self.profiles):
            return None
        return self.profiles[idx]

    def _connect_terminal(self) -> None:
        profile = self._selected_profile()
        if not profile:
            QMessageBox.warning(self, "No Profile", "Create/select a profile first.")
            return

        try:
            if self.ffi is not None:
                self._disconnect_terminal()
            lib_path = Path(os.environ.get("TERMINAL_FFI_LIB", str(DEFAULT_LIB_PATH)))
            self.ffi = TerminalFfiClient(lib_path)
            self.ffi.open_ssh(profile)
            self.terminal_stack.setCurrentIndex(1)
            self.connect_btn.setEnabled(False)
            self.disconnect_btn.setEnabled(True)
            self.poll_timer.start()
        except Exception as exc:
            QMessageBox.critical(self, "Connect Error", str(exc))
            if self.ffi is not None:
                self.ffi.destroy()
                self.ffi = None

    def _disconnect_terminal(self) -> None:
        self.poll_timer.stop()
        if self.ffi is not None:
            try:
                self.ffi.close()
            except Exception:
                pass
            self.ffi.destroy()
            self.ffi = None
        self.connect_btn.setEnabled(True)
        self.disconnect_btn.setEnabled(False)
        self.terminal_stack.setCurrentIndex(0)

    def _send_command(self) -> None:
        if not self.ffi:
            return
        text = self.command_input.text()
        if not text:
            return
        try:
            self.ffi.send_input(text.encode("utf-8") + b"\r")
            self.command_input.clear()
        except Exception as exc:
            QMessageBox.critical(self, "Input Error", str(exc))

    def _poll_terminal(self) -> None:
        if not self.ffi:
            return
        try:
            kind = self.ffi.poll_event(timeout_ms=5)
            if kind == TERMINAL_EVENT_NONE:
                return
            if kind == TERMINAL_EVENT_REDRAW:
                self.terminal_output.setPlainText(self.ffi.get_screen())
                self.terminal_output.moveCursor(QTextCursor.MoveOperation.End)
            elif kind == TERMINAL_EVENT_EOF:
                self._disconnect_terminal()
        except Exception as exc:
            self.poll_timer.stop()
            QMessageBox.critical(self, "Terminal Error", str(exc))

    def _refresh_remote_browser(self) -> None:
        profile = self._selected_profile()
        if not profile:
            self.remote_list.clear()
            self.remote_list.addItem("No profile selected. Select one and press Refresh.")
            return

        if self.remote_worker and self.remote_worker.isRunning():
            return

        password: str | None = None
        if profile.password_auth:
            password, ok = QInputDialog.getText(
                self,
                "SSH Password",
                f"Enter password for {profile.target}",
                QtLineEdit.EchoMode.Password,
            )
            if not ok:
                self.remote_status.setText("Refresh cancelled.")
                return

        self.refresh_remote_btn.setEnabled(False)
        self.remote_list.clear()
        self.remote_list.addItem("Loading remote directory...")
        self.remote_status.setText(f"Refreshing from {profile.target}:{profile.port}")

        self.remote_worker = RemoteBrowserWorker(profile, password)
        self.remote_worker.completed.connect(self._on_remote_refresh_success)
        self.remote_worker.failed.connect(self._on_remote_refresh_error)
        self.remote_worker.finished.connect(self._on_remote_refresh_finished)
        self.remote_worker.start()

    def _on_remote_refresh_success(self, entries: list, cwd: str) -> None:
        profile = self._selected_profile()
        self.remote_list.clear()
        if profile:
            self.remote_list.addItem(f"Profile: {profile.name}")
            self.remote_list.addItem(f"Target: {profile.target}:{profile.port}")
        self.remote_list.addItem(f"Path: {cwd}")
        self.remote_list.addItem("")

        if not entries:
            self.remote_list.addItem("(empty directory)")
        else:
            for entry in entries:
                if entry["is_dir"]:
                    self.remote_list.addItem(f"[D] {entry['name']}/")
                else:
                    self.remote_list.addItem(f"[F] {entry['name']} ({entry['size']} B)")

        self.remote_status.setText("Remote listing updated. Manual refresh only.")

    def _on_remote_refresh_error(self, error: str) -> None:
        self.remote_list.clear()
        self.remote_list.addItem("Remote browser refresh failed.")
        self.remote_list.addItem(error)
        self.remote_status.setText("Refresh failed.")
        QMessageBox.warning(self, "Remote Browser Error", error)

    def _on_remote_refresh_finished(self) -> None:
        self.refresh_remote_btn.setEnabled(True)
        self.remote_worker = None

    def closeEvent(self, event) -> None:  # type: ignore[override]
        self._disconnect_terminal()
        super().closeEvent(event)

    def _apply_splitter_style(self) -> None:
        # Modern style: large drag target, thin visual divider.
        self.setStyleSheet(
            """
            QWidget#remote_panel, QWidget#terminal_panel, QWidget#transfer_panel {
                background: #f6f8fb;
            }
            QWidget#transfer_card {
                background: #eef3f8;
                border-radius: 8px;
            }
            QSplitter::handle {
                background: transparent;
            }
            QSplitter::handle:horizontal {
                width: 8px;
                margin: 0;
                background: qlineargradient(
                    x1: 0, y1: 0, x2: 1, y2: 0,
                    stop: 0 rgba(0, 0, 0, 0),
                    stop: 0.44 rgba(0, 0, 0, 0),
                    stop: 0.50 rgba(108, 122, 137, 180),
                    stop: 0.56 rgba(0, 0, 0, 0),
                    stop: 1 rgba(0, 0, 0, 0)
                );
            }
            QSplitter::handle:vertical {
                height: 8px;
                margin: 0;
                background: qlineargradient(
                    x1: 0, y1: 0, x2: 0, y2: 1,
                    stop: 0 rgba(0, 0, 0, 0),
                    stop: 0.44 rgba(0, 0, 0, 0),
                    stop: 0.50 rgba(108, 122, 137, 180),
                    stop: 0.56 rgba(0, 0, 0, 0),
                    stop: 1 rgba(0, 0, 0, 0)
                );
            }
            QSplitter::handle:horizontal:hover {
                background: qlineargradient(
                    x1: 0, y1: 0, x2: 1, y2: 0,
                    stop: 0 rgba(0, 0, 0, 0),
                    stop: 0.38 rgba(0, 0, 0, 0),
                    stop: 0.50 rgba(69, 145, 231, 220),
                    stop: 0.62 rgba(0, 0, 0, 0),
                    stop: 1 rgba(0, 0, 0, 0)
                );
            }
            QSplitter::handle:vertical:hover {
                background: qlineargradient(
                    x1: 0, y1: 0, x2: 0, y2: 1,
                    stop: 0 rgba(0, 0, 0, 0),
                    stop: 0.38 rgba(0, 0, 0, 0),
                    stop: 0.50 rgba(69, 145, 231, 220),
                    stop: 0.62 rgba(0, 0, 0, 0),
                    stop: 1 rgba(0, 0, 0, 0)
                );
            }
            """
        )


def main() -> int:
    app = QApplication(sys.argv)
    window = MainWindow()
    window.show()
    return app.exec()


if __name__ == "__main__":
    raise SystemExit(main())
