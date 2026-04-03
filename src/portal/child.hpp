/**
 * @file child.hpp
 * @author Ruan Formigoni
 * @brief Spawns a child process and connects its I/O to pipes
 *
 * @copyright Copyright (c) 2025 Ruan Formigoni
 */

#pragma once

#include <chrono>
#include <csignal>
#include <fcntl.h>
#include <string>
#include <sys/prctl.h>
#include <sys/wait.h>
#include <thread>
#include <unistd.h>

#include "../std/expected.hpp"
#include "../lib/linux.hpp"
#include "../lib/env.hpp"
#include "../lib/subprocess.hpp"
#include "../db/portal/message.hpp"
#include "../db/portal/daemon.hpp"
#include "config.hpp"

namespace fs = std::filesystem;

/**
 * @namespace ns_portal::ns_child
 * @brief Child process spawning and I/O management for portal IPC
 *
 * This namespace handles the creation and management of child processes for the portal system.
 * It provides functions for spawning processes with their standard I/O streams redirected to
 * FIFO pipes, enabling communication between host and containerized processes. The spawned
 * processes can have custom environments and communicate their PID and exit codes through FIFOs.
 */
namespace ns_portal::ns_child
{

namespace ns_daemon = ns_db::ns_portal::ns_daemon;
namespace ns_message = ns_db::ns_portal::ns_message;


/**
 * @brief Writes a value to a fifo given a file path
 *
 * Opens the fifo file with a timeout of SECONDS_TIMEOUT and writes the data
 *
 * @param value The value to write as a single integer constant
 * @param path_fifo The path to the fifo file to open and write the data to
 * @return Value<void> Success or error
 */
[[nodiscard]] inline Value<void> write_fifo(int const value, fs::path const& path_fifo)
{
  // Write to fifo
  ssize_t bytes_written = ns_linux::open_write_with_timeout(path_fifo
    , std::chrono::seconds(SECONDS_TIMEOUT)
    , std::span<pid_t const>(&value, 1)
  );
  // Check success with number of written bytes
  return_if(bytes_written != sizeof(value), Error("E::Failed to write pid: {}", strerror(errno)));
  return {};
}

/**
 * @brief Forks a child process and waits for it to complete
 *
 * Spawns a child process with the specified command and arguments, redirects
 * its stdio to pipes, and waits for it to exit. Communicates the child's PID
 * and exit code through FIFOs to the portal daemon.
 *
 * @param logs Logging configuration with paths for log files
 * @param vec_argv Arguments to the child process (first element is the command)
 * @param message Message containing FIFO paths and environment for IPC
 * @return Value<void> Success or error
 *
 * @todo Forward grand child pid to a log file
 */
[[nodiscard]] inline Value<void> spawn(std::vector<std::string> const& vec_argv
  , ns_db::ns_portal::ns_message::Message const& message)
{
  using ns_subprocess::ArgsCallbackParent;
  using ns_subprocess::ArgsCallbackChild;
  // Split cmd / args
  fs::path command = ({
    auto program = Try(vec_argv.at(0));
    auto path_bin_program = ns_env::search_path(program);
    if(not path_bin_program)
    {
      write_fifo(-1, message.get_pid()).discard("C::Failed to write pid to fifo");
      write_fifo(1, message.get_exit()).discard("C::Failed to write exit code to fifo");
      return Error("E::Could not find program '{}'", program);
    }
    path_bin_program.value();
  });
  std::vector<std::string> args(vec_argv.begin()+1, vec_argv.end());
  // Spawn child with a callback to open and redirect FIFOs
  auto child = ns_subprocess::Subprocess(command)
    .with_args(args)
    .with_env(message.get_environment())
    .with_die_on_pid(getpid())
    .with_callback_child([&message]([[maybe_unused]] ns_subprocess::ArgsCallbackChild args) {
      // Open stdin FIFO for reading and redirect to stdin (FD 0)
      int fd_stdin = ns_linux::open_with_timeout(message.get_stdin()
        , std::chrono::seconds(SECONDS_TIMEOUT)
        , O_RDONLY
      );
      if (fd_stdin < 0 or dup2(fd_stdin, STDIN_FILENO) < 0) {
        logger("E::Failed to open/redirect stdin FIFO: {}", strerror(errno));
        _exit(1);
      }
      if (fd_stdin != STDIN_FILENO) close(fd_stdin);

      // Open stdout FIFO for writing and redirect to stdout (FD 1)
      int fd_stdout = ns_linux::open_with_timeout(message.get_stdout()
        , std::chrono::seconds(SECONDS_TIMEOUT)
        , O_WRONLY
      );
      if (fd_stdout < 0 or dup2(fd_stdout, STDOUT_FILENO) < 0) {
        logger("E::Failed to open/redirect stdout FIFO: {}", strerror(errno));
        _exit(1);
      }
      if (fd_stdout != STDOUT_FILENO) close(fd_stdout);

      // Open stderr FIFO for writing and redirect to stderr (FD 2)
      int fd_stderr = ns_linux::open_with_timeout(message.get_stderr()
        , std::chrono::seconds(SECONDS_TIMEOUT)
        , O_WRONLY
      );
      if (fd_stderr < 0 or dup2(fd_stderr, STDERR_FILENO) < 0) {
        logger("E::Failed to open/redirect stderr FIFO: {}", strerror(errno));
        _exit(1);
      }
      if (fd_stderr != STDERR_FILENO) close(fd_stderr);
    })
    .spawn();

  // Write pid to fifo
  pid_t pid_child = child->get_pid().value_or(-1);
  write_fifo(pid_child, message.get_pid()).discard("C::Failed to write pid to fifo");

  // Start heartbeat writer — the dispatcher's sentinel process monitors this FIFO.
  // While we write, the sentinel stays alive. When we stop, the sentinel gets EOF
  // and exits, causing the dispatcher's redirect loops to stop.
  std::jthread thread_heartbeat([&message](std::stop_token stop)
  {
    int fd = ::open(message.get_heartbeat().c_str(), O_WRONLY);
    if(fd < 0) { return; }
    char beat = 0;
    while(not stop.stop_requested())
    {
      ::write(fd, &beat, 1);
      std::this_thread::sleep_for(std::chrono::milliseconds{100});
    }
    ::close(fd);
  });

  // Start signal monitor — the dispatcher writes signal numbers to this FIFO
  // when the user presses Ctrl+C etc. We read them and forward to the grandchild
  // via kill(), which works because both are on the host in the same PID namespace.
  std::jthread thread_signal([pid_child, &message]
  {
    int fd = ::open(message.get_signal().c_str(), O_RDONLY);
    if(fd < 0) { return; }
    int sig;
    while(::read(fd, &sig, sizeof(sig)) == sizeof(sig))
    {
      if(pid_child > 0) { ::kill(pid_child, sig); }
    }
    ::close(fd);
  });

  // Wait for child to finish
  int code = Pop(child->wait(), "E::Child exited abnormally");
  logger("D::Exit code: {}", code);
  // Stop heartbeat — sentinel gets EOF and exits, redirect loops stop
  thread_heartbeat = {};
  // Send exit code of child through a fifo
  write_fifo(code, message.get_exit()).discard("C::Failed to write exit code to fifo");
  return {};
}

/**
 * @brief Forks and executes a new child process
 *
 * Sets up child logging, extracts the command from the message, and spawns
 * the child process. This function exits the parent process after spawning.
 *
 * @param logs Logging configuration with paths for log files
 * @param message The message containing the command, environment, and FIFO paths
 * @return Value<void> Success or error (note: exits on success via _exit(0))
 */
[[nodiscard]] inline Value<void> spawn(ns_daemon::ns_log::Logs logs, ns_message::Message const& message)
{
  // Setup child logging
  fs::path path_file_log = ns_fs::placeholders_replace(logs.get_path_file_child(), getpid());
  Try(fs::create_directories(path_file_log.parent_path()));
  ns_log::set_sink_file(ns_fs::placeholders_replace(path_file_log, getpid()));
  // Get command from message
  auto vec_argv = message.get_command();
  // Ignore on empty command
  if ( vec_argv.empty() ) { return Error("E::Empty command"); }
  // Perform execve
  Pop(spawn(vec_argv, message));
  return {};
}

} // namespace ns_portal::ns_child