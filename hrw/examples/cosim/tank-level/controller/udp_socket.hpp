// A UDP socket that listens on one address and sends to another: the controller's end of
// Rumoca's [transport.udp] pair. Plain POSIX sockets, wrapped so the descriptor is closed
// exactly once (RAII), with errors reported as exceptions carrying errno's text.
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
    // Bind to listen_ip:listen_port and remember send_ip:send_port as the destination.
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
        destination_ = address(send_ip, send_port);
    }

    ~UdpSocket() {
        if (fd_ >= 0) {
            ::close(fd_);
        }
    }

    // One owner per descriptor: no copies (they would close it twice).
    UdpSocket(const UdpSocket&) = delete;
    UdpSocket& operator=(const UdpSocket&) = delete;

    void send(std::span<const std::uint8_t> bytes) const {
        const ssize_t sent = ::sendto(fd_, bytes.data(), bytes.size(), 0,
                                      reinterpret_cast<const sockaddr*>(&destination_),
                                      sizeof destination_);
        if (sent < 0) {
            fail("sendto");
        }
    }

    // Wait up to `timeout` for one datagram. Returns its size, or nothing on timeout. A
    // timeout of 0 waits for ever (SO_RCVTIMEO's own meaning of 0).
    // A datagram larger than `buffer` is truncated by the kernel; the caller's size check
    // will then reject it.
    std::optional<std::size_t> receive(std::span<std::uint8_t> buffer,
                                       std::chrono::milliseconds timeout) const {
        timeval tv{};
        tv.tv_sec = static_cast<time_t>(timeout.count() / 1000);
        tv.tv_usec = static_cast<suseconds_t>((timeout.count() % 1000) * 1000);
        if (::setsockopt(fd_, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof tv) < 0) {
            fail("setsockopt SO_RCVTIMEO");
        }
        // recv with a timeout returns EINTR when the process was paused and resumed, as a
        // debugger's Pause does (signal(7)). Nothing went wrong, so wait again.
        ssize_t n = 0;
        do {
            n = ::recv(fd_, buffer.data(), buffer.size(), 0);
        } while (n < 0 && errno == EINTR);
        if (n < 0) {
            if (errno == EAGAIN || errno == EWOULDBLOCK) {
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
    sockaddr_in destination_{};
};
