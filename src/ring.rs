//! A fixed-capacity ring buffer that performs **no allocation after
//! construction**.
//!
//! The backing store is sized once in [`RingBuffer::new`] and is never grown or
//! shrunk. `push` returns the value back as an `Err` when the buffer is full;
//! `pop` returns `None` when empty. Neither operation can panic.

/// A bounded FIFO queue backed by a pre-allocated, fixed-size store.
#[derive(Debug)]
pub struct RingBuffer<T> {
    slots: Vec<Option<T>>,
    head: usize,
    len: usize,
    capacity: usize,
}

impl<T> RingBuffer<T> {
    /// Create a ring buffer that can hold up to `capacity` items.
    ///
    /// The backing storage is allocated exactly once, here. A capacity of `0`
    /// is permitted: such a buffer is always full (`push` always returns `Err`)
    /// and always empty (`pop` always returns `None`), and never panics.
    pub fn new(capacity: usize) -> Self {
        let mut slots = Vec::with_capacity(capacity);
        for _ in 0..capacity {
            slots.push(None);
        }
        Self {
            slots,
            head: 0,
            len: 0,
            capacity,
        }
    }

    /// Maximum number of items the buffer can hold.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Current number of buffered items.
    pub fn len(&self) -> usize {
        self.len
    }

    /// `true` if there are no buffered items.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// `true` if the buffer cannot accept another item.
    pub fn is_full(&self) -> bool {
        self.len == self.capacity
    }

    /// Append `value` to the back of the queue.
    ///
    /// Returns `Ok(())` on success, or `Err(value)` (handing the value back) if
    /// the buffer is full. Never allocates, never panics.
    pub fn push(&mut self, value: T) -> Result<(), T> {
        if self.is_full() {
            return Err(value);
        }
        let idx = (self.head + self.len) % self.capacity;
        self.slots[idx] = Some(value);
        self.len += 1;
        Ok(())
    }

    /// Remove and return the item at the front of the queue, or `None` if empty.
    pub fn pop(&mut self) -> Option<T> {
        if self.is_empty() {
            return None;
        }
        let value = self.slots[self.head].take();
        self.head = (self.head + 1) % self.capacity;
        self.len -= 1;
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_then_pop_is_fifo() {
        let mut rb = RingBuffer::new(4);
        rb.push(1).unwrap();
        rb.push(2).unwrap();
        rb.push(3).unwrap();
        assert_eq!(rb.pop(), Some(1));
        assert_eq!(rb.pop(), Some(2));
        assert_eq!(rb.pop(), Some(3));
        assert_eq!(rb.pop(), None);
    }

    #[test]
    fn push_on_full_returns_err_without_panic() {
        let mut rb = RingBuffer::new(2);
        assert!(rb.push(1).is_ok());
        assert!(rb.push(2).is_ok());
        assert!(rb.is_full());
        // Overflow: value handed back, no panic.
        assert_eq!(rb.push(99), Err(99));
        assert_eq!(rb.len(), 2);
    }

    #[test]
    fn pop_on_empty_returns_none() {
        let mut rb: RingBuffer<i32> = RingBuffer::new(3);
        assert_eq!(rb.pop(), None);
        assert!(rb.is_empty());
    }

    #[test]
    fn wraps_around_without_growing() {
        let mut rb = RingBuffer::new(3);
        rb.push(1).unwrap();
        rb.push(2).unwrap();
        assert_eq!(rb.pop(), Some(1)); // head advances
        rb.push(3).unwrap();
        rb.push(4).unwrap(); // wraps into freed slot
        assert!(rb.push(5).is_err()); // full at capacity 3
        assert_eq!(rb.pop(), Some(2));
        assert_eq!(rb.pop(), Some(3));
        assert_eq!(rb.pop(), Some(4));
        assert_eq!(rb.pop(), None);
        assert_eq!(rb.capacity(), 3);
    }

    #[test]
    fn zero_capacity_is_safe() {
        let mut rb = RingBuffer::new(0);
        assert!(rb.is_full());
        assert!(rb.is_empty());
        assert_eq!(rb.push(1), Err(1));
        assert_eq!(rb.pop(), None);
    }

    #[test]
    fn len_tracks_pushes_and_pops() {
        let mut rb = RingBuffer::new(8);
        assert_eq!(rb.len(), 0);
        rb.push(10).unwrap();
        rb.push(20).unwrap();
        assert_eq!(rb.len(), 2);
        rb.pop();
        assert_eq!(rb.len(), 1);
    }
}
