#!/bin/bash

# Clean previous local binary copy (non-destructive to user files)
rm -f ./0-shell

# Navigate to the project directory
cd "$(dirname "$0")"

# Build the project
echo "Building the project..."
if cargo build --release; then
    echo "Build successful."

    # Copy the binary to project root with desired name
    BINARY_NAME="zero"  # Cargo bin name
    BUILD_PATH="target/release/$BINARY_NAME"
    DEST_PATH="./0-shell"

    if [ -f "$BUILD_PATH" ]; then
        cp "$BUILD_PATH" "$DEST_PATH"
        echo "Binary copied to $DEST_PATH."
    else
        echo "Error: Build output not found at $BUILD_PATH."
        exit 1
    fi
else
    echo "Build failed."
    exit 1
fi
