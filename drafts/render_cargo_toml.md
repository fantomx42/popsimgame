[package]
name = "render"
version.workspace = true
edition.workspace = true

[dependencies]
sim-core = { path = "../sim-core" }
ash = "0.38"
ash-window = "0.13"
egui = "0.29"
egui-winit = "0.29"
egui-ash-renderer = "0.6"
raw-window-handle = "0.6"
winit = "0.30"