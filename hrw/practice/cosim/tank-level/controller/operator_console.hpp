// The operator's console: single keys read from the terminal without blocking the control
// loop. This is the tank's stand-in for an RBMK operator's panel (withdraw or insert rods,
// press AZ-5): the operator acts whenever they like, and the loop keeps its period.
//
// The terminal is put in non-canonical mode (each key arrives at once, without Enter)
// with echo off, and restored when the console is destroyed (RAII), even when the program
// leaves through an exception. ISIG is left on, so Ctrl-C still stops the program.
#pragma once

#include <poll.h>
#include <termios.h>
#include <unistd.h>

#include <optional>

class OperatorConsole {
public:
    // Takes over the terminal only when standard input is one; otherwise (input piped,
    // or run by a script) the console is inactive and key() never returns a key.
    OperatorConsole() {
        if (::isatty(STDIN_FILENO) == 0 || ::tcgetattr(STDIN_FILENO, &saved_) != 0) {
            return;
        }
        termios raw = saved_;
        raw.c_lflag &= static_cast<tcflag_t>(~(ICANON | ECHO));
        raw.c_cc[VMIN] = 0;   // a read returns at once, with or without a key
        raw.c_cc[VTIME] = 0;
        active_ = ::tcsetattr(STDIN_FILENO, TCSANOW, &raw) == 0;
    }

    ~OperatorConsole() {
        if (active_) {
            ::tcsetattr(STDIN_FILENO, TCSANOW, &saved_);
        }
    }

    OperatorConsole(const OperatorConsole&) = delete;
    OperatorConsole& operator=(const OperatorConsole&) = delete;

    bool active() const { return active_; }

    // The next key pressed, if one is waiting. Never blocks.
    std::optional<char> key() const {
        if (!active_) {
            return std::nullopt;
        }
        pollfd input{STDIN_FILENO, POLLIN, 0};
        if (::poll(&input, 1, 0) <= 0) {
            return std::nullopt;
        }
        char c = 0;
        if (::read(STDIN_FILENO, &c, 1) != 1) {
            return std::nullopt;
        }
        return c;
    }

private:
    termios saved_{};
    bool active_ = false;
};
