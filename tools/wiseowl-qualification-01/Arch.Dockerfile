FROM archlinux@sha256:ff915a70e9b20e35d4bd0b596df4d5955ad252c3df03b9fcc8f71890ea5ae334 AS headless
RUN pacman -Syu --noconfirm --needed python git && pacman -Scc --noconfirm

FROM headless AS graphical
RUN pacman -S --noconfirm --needed hyprland mesa grim wl-clipboard && pacman -Scc --noconfirm
