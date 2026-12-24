## ADDED Requirements

### Requirement: Real layer-zero static sliding attention
<!-- id: inkling2-first-swa-01 -->
The packed Inkling path SHALL run embedding lookup and the physical layer-zero static sliding attention branch through existing backend projections and checked GGUF reads.

#### Scenario: A multi-position sequence exercises real state
- **WHEN** five fixed, valid token IDs are processed in order using the actual packed embedding, static short-convolution and attention ranges
- **THEN** the stage outputs match an independent numerical reference, including the position with all three previous short-convolution lags and the position after the oldest lag is replaced

### Requirement: Failure atomicity
<!-- id: inkling2-first-swa-02 -->
The attention slice SHALL commit new short-convolution and K/V state only after all arithmetic and required reads succeed.

#### Scenario: Late projection range is missing
- **WHEN** a required later tensor cannot be read
- **THEN** the position and prior history are unchanged and retrying with the complete source reproduces the expected output
