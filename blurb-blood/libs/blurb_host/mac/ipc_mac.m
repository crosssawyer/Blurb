#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>
#include "blurb_host.h"

typedef struct {
    int fd;
    char path[256];
} BlurbIpcServer;

uint64_t blurb_mac_ipc_listen(const uint8_t *path, uint64_t len) {
    if (!path || len == 0 || len >= 100) return 0;
    char sock_path[104];
    memcpy(sock_path, path, (size_t)len);
    sock_path[len] = '\0';

    unlink(sock_path);
    int fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (fd < 0) return 0;

    int flags = fcntl(fd, F_GETFL, 0);
    if (flags >= 0) {
        (void)fcntl(fd, F_SETFL, flags | O_NONBLOCK);
    }

    struct sockaddr_un addr;
    memset(&addr, 0, sizeof(addr));
    addr.sun_family = AF_UNIX;
    strncpy(addr.sun_path, sock_path, sizeof(addr.sun_path) - 1);

    if (bind(fd, (struct sockaddr *)&addr, sizeof(addr)) != 0) {
        close(fd);
        return 0;
    }
    if (listen(fd, 8) != 0) {
        close(fd);
        unlink(sock_path);
        return 0;
    }

    BlurbIpcServer *srv = (BlurbIpcServer *)calloc(1, sizeof(BlurbIpcServer));
    if (!srv) {
        close(fd);
        unlink(sock_path);
        return 0;
    }
    srv->fd = fd;
    strncpy(srv->path, sock_path, sizeof(srv->path) - 1);
    return (uint64_t)(uintptr_t)srv;
}

uint64_t blurb_mac_ipc_poll(uint64_t handle, uint8_t *out, uint64_t cap) {
    if (!handle || !out || cap == 0) return 0;
    BlurbIpcServer *srv = (BlurbIpcServer *)(uintptr_t)handle;
    int client = accept(srv->fd, NULL, NULL);
    if (client < 0) return 0;

    struct timeval tv;
    tv.tv_sec = 0;
    tv.tv_usec = 50000; // 50ms read timeout
    (void)setsockopt(client, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));

    uint64_t total = 0;
    while (total < cap) {
        ssize_t n = read(client, out + total, (size_t)(cap - total));
        if (n <= 0) break;
        total += (uint64_t)n;
        if (out[total - 1] == '\n') break;
    }
    close(client);
    return total;
}

uint64_t blurb_mac_ipc_close(uint64_t handle) {
    if (!handle) return 0;
    BlurbIpcServer *srv = (BlurbIpcServer *)(uintptr_t)handle;
    if (srv->fd >= 0) close(srv->fd);
    if (srv->path[0] != '\0') unlink(srv->path);
    free(srv);
    return 1;
}

uint64_t blurb_mac_ipc_send(const uint8_t *path, uint64_t path_len, const uint8_t *msg, uint64_t msg_len) {
    if (!path || path_len == 0 || path_len >= 100 || !msg || msg_len == 0) return 0;
    char sock_path[104];
    memcpy(sock_path, path, (size_t)path_len);
    sock_path[path_len] = '\0';

    int fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (fd < 0) return 0;

    struct sockaddr_un addr;
    memset(&addr, 0, sizeof(addr));
    addr.sun_family = AF_UNIX;
    strncpy(addr.sun_path, sock_path, sizeof(addr.sun_path) - 1);

    if (connect(fd, (struct sockaddr *)&addr, sizeof(addr)) != 0) {
        close(fd);
        return 0;
    }
    uint64_t sent = 0;
    while (sent < msg_len) {
        ssize_t n = write(fd, msg + sent, (size_t)(msg_len - sent));
        if (n <= 0) break;
        sent += (uint64_t)n;
    }
    const char nl = '\n';
    (void)write(fd, &nl, 1);
    close(fd);
    return sent == msg_len ? 1 : 0;
}
