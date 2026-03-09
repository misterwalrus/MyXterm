Development Planning Document

## PyQt5 SSH Client with SCP/SFTP File Transfer

## 1. Purpose

This document defines a practical development plan for building a
desktop application in Python with a PyQt5 user interface that:

-   Connects to remote systems over SSH
-   Executes remote commands
-   Supports file transfer
-   Provides a clean, user-friendly desktop experience
-   Is developed in controlled phases with clearly defined milestones

The goal is not to immediately build a full replacement for mature tools
like MobaXterm or WinSCP. The goal is to build a reliable, maintainable
application in increments, with each milestone delivering something
testable and useful.

------------------------------------------------------------------------

## 2. Project Objectives

### Primary objectives

-   Build a desktop SSH client with a graphical interface
-   Allow users to save and manage connection profiles
-   Support password-based and key-based authentication
-   Execute remote commands and display output
-   Provide file upload and download capability
-   Keep the UI responsive during network operations
-   Deliver the application through defined milestones

### Secondary objectives

-   Create a codebase that is modular and easy to extend
-   Prepare the project for future features such as remote browsing,
    tabbed sessions, and terminal emulation
-   Establish a development process with measurable checkpoints

------------------------------------------------------------------------

## 3. Recommended Scope Strategy

The most important planning rule is:

**Do not try to build everything at once.**

A desktop SSH application can grow in complexity quickly. The project
should be divided into phases so that:

-   each phase produces a usable result
-   risk is reduced early
-   design mistakes are detected early
-   progress can be measured against milestones

### In scope for early milestones

-   SSH connection
-   host profile management
-   remote command execution
-   command output display
-   file upload and download
-   basic progress and error reporting

### Out of scope for early milestones

-   advanced remote file manager
-   multi-tab session system
-   plugin system

------------------------------------------------------------------------

## 4. High-Level Functional Requirements

### Connection Management

-   Create, edit, delete, and save host profiles
-   Store hostname, port, username, authentication type
-   Support password authentication
-   Support private key authentication
-   Connect and disconnect cleanly
-   Show connection status

### Command Execution

-   Provide a command input field
-   Execute commands on the remote host
-   Display stdout and stderr
-   Show exit status when available
-   Prevent UI freezing during execution

### File Transfer

-   Upload files to remote host
-   Download files from remote host
-   Show progress for large files
-   Show transfer success or failure
-   Prefer SFTP for extensibility

### Error Handling

Handle:

-   authentication failures
-   host unreachable
-   timeout
-   permission denied
-   file not found
-   transfer interruption

### Logging

Log:

-   connection attempts
-   command execution
-   file transfers

Separate developer logs from user status messages.

------------------------------------------------------------------------

## 5. Non-Functional Requirements

-   Responsive UI
-   Clean separation between UI and backend
-   Maintainable architecture
-   Secure credential handling
-   Testable components
-   Cross-platform readiness

------------------------------------------------------------------------

## 6. Suggested Technical Stack

**UI**

-   PyQt5

**SSH Backend**

-   Paramiko

**File Transfer**

-   Paramiko SFTPClient
-   Optional SCP module

**Concurrency**

-   QThread or QRunnable

**Configuration Storage**

-   JSON, INI, or SQLite

**Packaging**

-   PyInstaller

------------------------------------------------------------------------

## 7. Proposed Architecture

### Presentation Layer

Handles UI components.

Examples:

-   MainWindow
-   ConnectionDialog
-   FileTransferDialog
-   ProfileManagerWidget

### Service Layer

Handles business logic.

Examples:

-   SSHService
-   TransferService
-   ProfileService
-   LogService

### Worker Layer

Background operations.

Examples:

-   ConnectWorker
-   CommandWorker
-   UploadWorker
-   DownloadWorker

### Model Layer

Data structures.

Examples:

-   HostProfile
-   CommandResult
-   TransferJob
-   AppSettings

------------------------------------------------------------------------

# Milestone-Based Development Plan

## Milestone 0 -- Project Definition

Goal:

Define scope, architecture, and development standards.

Deliverables:

-   requirements document
-   architecture overview
-   repository structure
-   milestone roadmap

Acceptance Criteria:

-   MVP scope defined
-   architecture documented
-   repository created

------------------------------------------------------------------------

## Milestone 1 -- Application Shell

Goal:

Create the PyQt application framework.

Scope:

-   main window
-   layout panels
-   status bar
-   startup and shutdown behavior

Deliverables:

-   runnable PyQt5 application
-   UI skeleton

Acceptance Criteria:

-   application launches successfully
-   main UI layout visible

------------------------------------------------------------------------

## Milestone 2 -- SSH Connection Core

Goal:

Establish SSH connections.

Scope:

-   connect to host
-   disconnect
-   password authentication
-   connection status indicators

Deliverables:

-   SSH service class
-   connection dialog
-   background connection worker

Acceptance Criteria:

-   successful connection to test server
-   UI remains responsive

------------------------------------------------------------------------

## Milestone 3 -- Command Execution

Goal:

Run remote commands.

Scope:

-   command input field
-   execute command
-   display stdout and stderr

Deliverables:

-   command worker
-   output display widget

Acceptance Criteria:

-   commands execute correctly
-   output displayed properly

------------------------------------------------------------------------

## Milestone 4 -- Interactive Terminal

Goal:

Provide an interactive terminal emulator over SSH using a persistent PTY channel.

Scope:

-   open an interactive terminal session over SSH using a PTY
-   render terminal output in a dedicated UI widget
-   send keystrokes from the user to the remote shell
-   support basic interactive programs (e.g., vim, top, less)
-   handle window resize events (at least width/height)

Deliverables:

-   TerminalService for managing PTY-based channels
-   terminal widget integrated into the main window
-   basic keyboard input and screen rendering loop

Acceptance Criteria:

-   user can open a terminal session after connecting
-   commands typed in the terminal behave like an SSH terminal
-   interactive programs (vim, top, less) function correctly
-   closing the terminal cleans up the underlying PTY/channel

------------------------------------------------------------------------

## Milestone 5 -- Profile Management

Goal:

Save reusable connection profiles with password and SSH key support.

Scope:

-   create profile
-   edit profile
-   delete profile
-   persist profiles locally
-   support password authentication
-   support SSH key authentication
-   auto-discover keys from ~/.ssh/ folder

Deliverables:

-   HostProfile model
-   profile storage service
-   profile management UI
-   SSH key file picker

Acceptance Criteria:

-   profiles persist across restarts
-   can connect using saved password
-   can connect using SSH key file

------------------------------------------------------------------------

## Milestone 6 -- File Transfer MVP

Goal:

Add upload and download capability.

Scope:

-   upload files
-   download files
-   progress indicators

Deliverables:

-   transfer service
-   transfer dialogs
-   transfer workers

Acceptance Criteria:

-   upload and download function correctly

------------------------------------------------------------------------

## Milestone 7 -- Remote File Browsing

Goal:

Browse remote directories.

Scope:

-   list directories
-   navigate folders
-   select files

Deliverables:

-   remote browser UI
-   SFTP directory integration

Acceptance Criteria:

-   users can browse remote filesystem

------------------------------------------------------------------------

## Milestone 8 -- Security Improvements

Goal:

Improve credential handling and host verification.

Scope:

-   encrypted password storage (keyring/keychain)
-   SSH key passphrase support
-   host key verification
-   known_hosts management

Deliverables:

-   secure credential storage implementation
-   host key verification UI
-   credential policy documentation

Acceptance Criteria:

-   passwords stored securely (not plain text)
-   host key verification prevents MITM attacks
-   encrypted SSH keys work with passphrase prompt

------------------------------------------------------------------------

## Milestone 9 -- UI Streamlining

Goal:

Simplify the user interface by focusing on the terminal workflow.

Scope:

-   remove command console panel
-   auto-open terminal on connection
-   streamline main window layout
-   terminal in dedicated region (not popup)
-   improve terminal as primary interface

Deliverables:

-   simplified layout with terminal region
-   terminal auto-opens on connect
-   cleaner, more focused UI

Acceptance Criteria:

-   terminal opens automatically when connected
-   terminal appears in main window region
-   command console removed from main window
-   UI is cleaner and less cluttered
-   single connection at a time

------------------------------------------------------------------------

## Milestone 10 -- Multi-Connection Tabs

Goal:

Support multiple simultaneous SSH connections with tabbed interface.

Scope:

-   multiple concurrent SSH connections
-   tabbed interface for terminals
-   tab management (rename, close, switch)
-   tab customization (background colors)
-   per-tab state management

Deliverables:

-   QTabWidget for multiple terminals
-   connection manager for multiple sessions
-   tab context menu (rename, close, color)
-   proper cleanup when closing tabs

Acceptance Criteria:

-   can connect to multiple servers simultaneously
-   each connection has its own tab
-   tabs can be renamed
-   tabs can have custom background colors
-   closing a tab only disconnects that session
-   file transfers work with active tab's connection

------------------------------------------------------------------------

## Milestone 11 -- Usability and Stability

Goal:

Improve user experience and reliability.

Scope:

-   improved error messages
-   UI polish
-   bug fixes

Deliverables:

-   stable internal release candidate

Acceptance Criteria:

-   application stable in common workflows

------------------------------------------------------------------------

## Milestone 12 -- Packaging and Release

Goal:

Prepare application for distribution.

Scope:

-   executable packaging
-   install instructions
-   release notes

Deliverables:

-   packaged executable
-   documentation

Acceptance Criteria:

-   application runs without development environment

------------------------------------------------------------------------

# Milestone Template

For tracking progress:

-   Milestone Name
-   Goal
-   In Scope
-   Out of Scope
-   Deliverables
-   Risks
-   Acceptance Criteria
-   Estimated Duration
-   Status

------------------------------------------------------------------------

# Development Workflow

1.  Define milestone scope
2.  Break milestone into tasks
3.  Implement incrementally
4.  Test against acceptance criteria
5.  Review and close milestone

------------------------------------------------------------------------

# Testing Strategy

### Unit Tests

-   profile validation
-   configuration storage

### Integration Tests

-   SSH connection
-   authentication
-   file transfer

### Manual Test Checklist

-   valid login
-   invalid login
-   run command
-   upload file
-   download file
-   disconnect during transfer

------------------------------------------------------------------------

# Definition of Done

A milestone is complete when:

-   features implemented
-   acceptance criteria satisfied
-   documentation updated
-   known limitations recorded

------------------------------------------------------------------------

# Recommended First Release

The first usable version should include:

-   host profiles
-   SSH connect/disconnect
-   password and key authentication
-   command execution
-   upload/download
-   simple remote browsing
-   packaged application
