FROM rust:1
RUN rustup component add clippy && useradd -m audit && mkdir /cargo && chown audit /cargo
USER audit
