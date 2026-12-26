use crate::sync_protocols::SyncProtocol;

pub struct Udp {
    socket: std::net::UdpSocket,
}

impl Udp {
    pub fn new() -> Self {
        let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        Self { socket }
    }
}

impl SyncProtocol for Udp {}
