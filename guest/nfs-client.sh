#!/usr/bin/env bash
set -Eeuo pipefail

if [[ "$#" -ne 1 ]]; then
  echo "Usage: nfs-client.sh <server-ip>" >&2
  exit 2
fi

server_ip="$1"
export_path="/srv/rdma-lab"

modprobe xprtrdma
mkdir -p /mnt/nfs-tcp /mnt/nfs-rdma

if mountpoint -q /mnt/nfs-rdma; then
  umount /mnt/nfs-rdma
fi
if mountpoint -q /mnt/nfs-tcp; then
  umount /mnt/nfs-tcp
fi

# NFSv4 shares a client transport for concurrent mounts of the same server
# identity. Validate RDMA first, unmount it, then validate TCP separately so
# neither mount silently inherits the transport selected by the first one.
mount -t nfs \
  -o vers=4.2,proto=rdma,port=20049,nosharecache \
  "${server_ip}:${export_path}" /mnt/nfs-rdma

rdma_options="$(findmnt -n -o OPTIONS /mnt/nfs-rdma)"
if [[ "$rdma_options" != *"proto=rdma"* ]]; then
  echo "RDMA mount verification failed: ${rdma_options}" >&2
  exit 1
fi

echo "NFS/RDMA validation:"
findmnt /mnt/nfs-rdma
umount /mnt/nfs-rdma

mount -t nfs \
  -o vers=4.2,proto=tcp,port=2049,nosharecache \
  "${server_ip}:${export_path}" /mnt/nfs-tcp

tcp_options="$(findmnt -n -o OPTIONS /mnt/nfs-tcp)"
if [[ "$tcp_options" != *"proto=tcp"* ]]; then
  echo "TCP mount verification failed: ${tcp_options}" >&2
  exit 1
fi

echo
echo "NFS/TCP validation:"
findmnt /mnt/nfs-tcp
echo
echo "Both transports passed sequential validation."
echo "The TCP mount remains active; nfs-bench remounts each transport before testing it."
