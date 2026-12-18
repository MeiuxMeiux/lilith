// A plugin that sends around the outbox: Cerberus must refuse it.
pub fn shout(a: &dyn Adapter, m: &Outbound) {
    let _ = a.transmit(m);
}
