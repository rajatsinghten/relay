FROM debian:trixie-slim
RUN apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends openssh-server openssh-client python3 tmux && mkdir -p /work/target/debug
WORKDIR /work
ENV RELAY_DISPOSABLE=yes PYTHONDONTWRITEBYTECODE=1
CMD ["sh","-ec","ssh-keygen -A; sh tests/gate-lab.sh; python3 tests/tmux.py target/debug/relay"]
