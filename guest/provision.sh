#!/usr/bin/env bash
set -Eeuo pipefail

export DEBIAN_FRONTEND=noninteractive

requested_iface="${1:-}"

if [[ "${RDMA_LAB_USE_USTC_MIRROR:-1}" == "1" ]]; then
  sed -i \
    's|https\?://ports\.ubuntu\.com/ubuntu-ports|https://mirrors.ustc.edu.cn/ubuntu-ports|g' \
    /etc/apt/sources.list \
    /etc/apt/sources.list.d/*.list \
    /etc/apt/sources.list.d/*.sources 2>/dev/null || true
fi

apt-get update
apt-get install -y \
  build-essential \
  cmake \
  fio \
  ibverbs-providers \
  ibverbs-utils \
  infiniband-diags \
  iperf3 \
  iproute2 \
  libibverbs-dev \
  librdmacm-dev \
  nfs-common \
  nfs-kernel-server \
  perftest \
  pkg-config \
  rdma-core \
  rdmacm-utils \
  rustc \
  cargo \
  strace \
  tcpdump

kernel_extras="linux-modules-extra-$(uname -r)"
if [[ "$(dpkg-query -W -f='${db:Status-Abbrev}' "$kernel_extras" 2>/dev/null || true)" != "ii "* ]]; then
  apt-get install -y "$kernel_extras" || {
    echo "Warning: ${kernel_extras} is unavailable; checking built-in modules." >&2
  }
fi

install -d -m 0755 /etc/default
if [[ -n "$requested_iface" ]]; then
  printf 'RDMA_LAB_RXE_IFACE=%q\n' "$requested_iface" > /etc/default/rdma-lab-rxe
elif [[ -e /sys/class/net/rdma0 ]]; then
  printf '%s\n' 'RDMA_LAB_RXE_IFACE=rdma0' > /etc/default/rdma-lab-rxe
else
  : > /etc/default/rdma-lab-rxe
fi

install -m 0755 /dev/stdin /usr/local/sbin/rdma-lab-rxe <<'SCRIPT'
#!/usr/bin/env bash
set -Eeuo pipefail

modprobe ib_uverbs
modprobe rdma_cm
modprobe rdma_rxe

iface="${RDMA_LAB_RXE_IFACE:-}"
if [[ -z "$iface" ]]; then
  iface="$(ip -4 route show default | awk 'NR == 1 {print $5}')"
fi
if [[ -z "$iface" ]]; then
  echo "No interface was selected for Soft-RoCE." >&2
  exit 1
fi
if [[ ! -e "/sys/class/net/${iface}" ]]; then
  echo "Soft-RoCE interface does not exist: ${iface}" >&2
  exit 1
fi

if ! rdma link show | grep -Eq '^link rxe0/'; then
  rdma link add rxe0 type rxe netdev "$iface"
fi

rdma link show
ibv_devices
SCRIPT

install -m 0644 /dev/stdin /etc/systemd/system/rdma-lab-rxe.service <<'UNIT'
[Unit]
Description=Create the Soft-RoCE device for the RDMA learning lab
Wants=network-online.target
After=network-online.target

[Service]
Type=oneshot
EnvironmentFile=-/etc/default/rdma-lab-rxe
ExecStart=/usr/local/sbin/rdma-lab-rxe
RemainAfterExit=yes

[Install]
WantedBy=multi-user.target
UNIT

printf '%s\n' \
  ib_uverbs \
  rdma_cm \
  rdma_rxe > /etc/modules-load.d/rdma-lab.conf

systemctl daemon-reload
systemctl enable --now rdma-lab-rxe.service

echo
echo "Soft-RoCE provisioned successfully:"
rdma link show
ibv_devinfo -d rxe0
