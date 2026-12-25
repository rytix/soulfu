# Desert art migration (work in progress)

Base: Rust master's Forest integration (bbfa40c17bdab88bfa6e539c8a6c5cee06d6ece7).
Source: Kenzorn legacy desert branch d74aad3c547e58a392d163b488f1baa870766624.

95 binary assets copied byte-for-byte: 22 room layouts, 26 models, and 47 images.
The Sunforged equipment art and Sand Spirit motion are included.
The room layouts are not linked into the campaign; creature AI, gates, shops, item IDs,
loot, traps and remaining art approval still need to be implemented in the Rust project.
The renderer recognizes the exact fine-contour DDD marker on the imported models.
Original models retain their existing outlines. No C source went into this branch.
The Rust asset tests load the archive and build the imported rooms without a window.
