# TODO

1. Storage.rs - Race condition potential

* get() takes &self but checks expiry without cleanup
* Could return expired entry if checked between Instant::now() calls
* Should use &mut self and remove expired entries
