#!/usr/bin/env bash
set -Eeuo pipefail

if [[ "$#" -ne 1 ]]; then
  echo "Usage: nfs-server.sh <client-ip>" >&2
  exit 2
fi

client_ip="$1"
export_dir="/srv/rdma-lab"

modprobe svcrdma
mkdir -p "$export_dir"

if ! mountpoint -q "$export_dir"; then
  mount -t tmpfs -o size=2G,mode=0777 rdma-lab-tmpfs "$export_dir"
fi

install -d -m 0755 /etc/exports.d
printf '%s %s(rw,async,insecure,no_subtree_check,no_root_squash)\n' \
  "$export_dir" "$client_ip" > /etc/exports.d/rdma-lab.exports

install -d -m 0755 /etc/nfs.conf.d
install -m 0644 /dev/stdin /etc/nfs.conf.d/rdma-lab.conf <<'CONF'
[nfsd]
rdma = yes
rdma-port = 20049
vers4 = yes
vers4.1 = yes
vers4.2 = yes
CONF

exportfs -rav
systemctl restart nfs-kernel-server

if ! grep -Eq '^rdma 20049$' /proc/fs/nfsd/portlist; then
  echo "NFS server did not open its RDMA listener." >&2
  echo "Kernel modules:" >&2
  lsmod | grep -E 'svcrdma|rpcrdma|rdma' >&2 || true
  echo "NFS listeners:" >&2
  cat /proc/fs/nfsd/portlist >&2 || true
  exit 1
fi

echo "NFS exports:"
exportfs -v
echo "NFS listeners:"
cat /proc/fs/nfsd/portlist

