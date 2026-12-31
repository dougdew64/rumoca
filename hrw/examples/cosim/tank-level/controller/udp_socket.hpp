// A UDP socket that listens on one address and sends to another: the controller's end of
// Rumoca's [transport.udp] pair. Errors become exceptions carrying errno's text.
//
// Who closes the descriptor (RAII):
//
//   socket()  -- fails --> nothing to close; throw
//      |
//   bind()    -- fails --> the constructor closes it, then throws: the destructor of an
//      |                   object that was never finished does not run
//   connect() -- fails --> the same
//      |
//   object finished -----> ~UdpSocket closes it, on a return or an exception
//
// One gap: an address that is not IPv4 throws after socket(), and nobody closes it.
#pragma once

#include <arpa/inet.h>
#include <netinet/in.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <unistd.h>

#include <cerrno>
#include <chrono>
#include <cstdint>
#include <cstring>
#include <optional>
#include <span>
#include <stdexcept>
#include <string>

class UdpSocket {
public:
    // Connecting a UDP socket sends nothing. It fixes the destination, so only that address
    // is heard from (Rumoca answers from the socket it listens on), and the kernel then
    // reports a datagram that reached no socket there: see refused().
    UdpSocket(const std::string& listen_ip, std::uint16_t listen_port,
              const std::string& send_ip, std::uint16_t send_port) {
        fd_ = ::socket(AF_INET, SOCK_DGRAM, 0);
        if (fd_ < 0) {
            fail("socket");
        }
        const sockaddr_in local = address(listen_ip, listen_port);
        if (::bind(fd_, reinterpret_cast<const sockaddr*>(&local), sizeof local) < 0) {
            const int bind_errno = errno;  // read it before close() can overwrite it
            ::close(fd_);
            throw std::runtime_error("bind " + listen_ip + ":" + std::to_string(listen_port) +
                                     ": " + std::strerror(bind_errno));
        }
        const sockaddr_in destination = address(send_ip, send_port);
        if (::connect(fd_, reinterpret_cast<const sockaddr*>(&destination), sizeof destination) < 0) {
            const int connect_errno = errno;
            ::close(fd_);
            throw std::runtime_error("connect " + send_ip + ":" + std::to_string(send_port) +
                                     ": " + std::strerror(connect_errno));
        }
    }

    ~UdpSocket() {
        if (fd_ >= 0) {
            ::close(fd_);
        }
    }

    // One owner per descriptor: no copies (they would close it twice).
    UdpSocket(const UdpSocket&) = delete;
    UdpSocket& operator=(const UdpSocket&) = delete;

    void send(std::span<const std::uint8_t> bytes) {
        refused_ = false;
        if (::send(fd_, bytes.data(), bytes.size(), 0) < 0) {
            if (errno != ECONNREFUSED) {
                fail("send");
            }
            refused_ = true;
        }
    }

    // Whether no socket was open where the last datagram went. receive() is what finds it
    // out; main.cpp draws how, above its call.
    bool refused() const { return refused_; }

    // Wait up to `timeout` (0: for ever) for one datagram. Returns its size, or nothing: on
    // timeout, or at once when refused(). The kernel truncates a datagram larger than
    // `buffer`; the caller's check then rejects it.
    std::optional<std::size_t> receive(std::span<std::uint8_t> buffer,
                                       std::chrono::milliseconds timeout) {
        if (refused_) {
            return std::nullopt;
        }
        timeval tv{};
        tv.tv_sec = static_cast<time_t>(timeout.count() / 1000);
        tv.tv_usec = static_cast<suseconds_t>((timeout.count() % 1000) * 1000);
        if (::setsockopt(fd_, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof tv) < 0) {
            fail("setsockopt SO_RCVTIMEO");
        }
        // EINTR: a debugger's Pause interrupted the wait (signal(7)). Wait again.
        ssize_t n = 0;
        do {
            n = ::recv(fd_, buffer.data(), buffer.size(), 0);
        } while (n < 0 && errno == EINTR);
        if (n < 0) {
            if (errno == EAGAIN || errno == EWOULDBLOCK) {
                return std::nullopt;
            }
            if (errno == ECONNREFUSED) {
                refused_ = true;
                return std::nullopt;
            }
            fail("recv");
        }
        return static_cast<std::size_t>(n);
    }

private:
    static sockaddr_in address(const std::string& ip, std::uint16_t port) {
        sockaddr_in addr{};
        addr.sin_family = AF_INET;
        addr.sin_port = htons(port);
        if (::inet_pton(AF_INET, ip.c_str(), &addr.sin_addr) != 1) {
            throw std::runtime_error("not an IPv4 address: " + ip);
        }
        return addr;
    }

    [[noreturn]] static void fail(const char* what) {
        throw std::runtime_error(std::string(what) + ": " + std::strerror(errno));
    }

    int fd_ = -1;
    bool refused_ = false;
};
