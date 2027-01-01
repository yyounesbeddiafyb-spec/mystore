use crate::domain::roles::{DebtStatus, OrderItemStatus, OrderStatus, ReadyMadeStatus};

/// Validates legal state transitions for Orders (Cases 1, 2, 3, and Mixed).
pub fn can_transition_order(from: OrderStatus, to: OrderStatus) -> bool {
    matches!(
        (from, to),
        (OrderStatus::InProgress, OrderStatus::ReadyForPickup)
            | (OrderStatus::InProgress, OrderStatus::PartiallyDelivered)
            | (OrderStatus::InProgress, OrderStatus::Delivered)
            | (OrderStatus::InProgress, OrderStatus::Cancelled)
            | (OrderStatus::ReadyForPickup, OrderStatus::PartiallyDelivered)
            | (OrderStatus::ReadyForPickup, OrderStatus::Delivered)
            | (OrderStatus::ReadyForPickup, OrderStatus::Cancelled)
            | (OrderStatus::PartiallyDelivered, OrderStatus::PartiallyDelivered)
            | (OrderStatus::PartiallyDelivered, OrderStatus::Delivered)
            | (OrderStatus::PartiallyDelivered, OrderStatus::Cancelled)
    )
}

/// Validates whether an order can still receive additional deposit payments.
pub fn can_add_order_deposit(status: OrderStatus) -> bool {
    matches!(
        status,
        OrderStatus::InProgress | OrderStatus::ReadyForPickup | OrderStatus::PartiallyDelivered
    )
}

/// Validates whether an individual order item can be marked READY.
pub fn can_mark_item_ready(status: OrderItemStatus) -> bool {
    matches!(status, OrderItemStatus::InProgress | OrderItemStatus::InAlteration)
}

/// Validates whether an individual order item can be sent back for free alteration/rework.
pub fn can_send_item_to_alteration(status: OrderItemStatus) -> bool {
    matches!(status, OrderItemStatus::Ready | OrderItemStatus::Delivered)
}

/// Validates legal state transitions for Ready-Made Abayas (Case 4).
pub fn can_transition_ready_made(from: ReadyMadeStatus, to: ReadyMadeStatus) -> bool {
    matches!(
        (from, to),
        (ReadyMadeStatus::InStock, ReadyMadeStatus::Sold)
            | (ReadyMadeStatus::InStock, ReadyMadeStatus::Damaged)
            | (ReadyMadeStatus::Sold, ReadyMadeStatus::InStock)
            | (ReadyMadeStatus::Sold, ReadyMadeStatus::Damaged)
    )
}

/// Validates legal state transitions for Customer Debts (Credit).
pub fn can_transition_debt(from: DebtStatus, to: DebtStatus) -> bool {
    matches!(
        (from, to),
        (DebtStatus::Open, DebtStatus::PartiallyPaid)
            | (DebtStatus::Open, DebtStatus::Paid)
            | (DebtStatus::Open, DebtStatus::WrittenOff)
            | (DebtStatus::Open, DebtStatus::Cancelled)
            | (DebtStatus::PartiallyPaid, DebtStatus::PartiallyPaid)
            | (DebtStatus::PartiallyPaid, DebtStatus::Paid)
            | (DebtStatus::PartiallyPaid, DebtStatus::WrittenOff)
            | (DebtStatus::PartiallyPaid, DebtStatus::Cancelled)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_state_machine_guards() {
        assert!(can_transition_order(OrderStatus::InProgress, OrderStatus::ReadyForPickup));
        assert!(can_transition_order(OrderStatus::InProgress, OrderStatus::Delivered));
        assert!(can_transition_order(OrderStatus::ReadyForPickup, OrderStatus::Cancelled));
        // Forbidden transitions
        assert!(!can_transition_order(OrderStatus::ReadyForPickup, OrderStatus::InProgress));
        assert!(!can_transition_order(OrderStatus::Delivered, OrderStatus::Cancelled));
        assert!(!can_transition_order(OrderStatus::Cancelled, OrderStatus::InProgress));
    }

    #[test]
    fn ready_made_state_machine_guards() {
        assert!(can_transition_ready_made(ReadyMadeStatus::InStock, ReadyMadeStatus::Sold));
        assert!(can_transition_ready_made(ReadyMadeStatus::Sold, ReadyMadeStatus::InStock));
        assert!(can_transition_ready_made(ReadyMadeStatus::Sold, ReadyMadeStatus::Damaged));
        assert!(!can_transition_ready_made(ReadyMadeStatus::Damaged, ReadyMadeStatus::InStock));
        assert!(!can_transition_ready_made(ReadyMadeStatus::Damaged, ReadyMadeStatus::Sold));
    }

    #[test]
    fn debt_state_machine_guards() {
        assert!(can_transition_debt(DebtStatus::Open, DebtStatus::PartiallyPaid));
        assert!(can_transition_debt(DebtStatus::PartiallyPaid, DebtStatus::Paid));
        assert!(!can_transition_debt(DebtStatus::Paid, DebtStatus::Open));
        assert!(!can_transition_debt(DebtStatus::WrittenOff, DebtStatus::Paid));
    }
}
