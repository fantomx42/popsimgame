use ash::{khr, vk, Device, Entry, Instance};
use egui::{Color32, Pos2, Rect, RichText, Stroke, Vec2};
use egui_ash_renderer::{DynamicRendering, Options, Renderer as EguiRenderer};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use sim_core::{
    FaithTradition, FaunaKind, MoralAxis, RecipeKind, ResourceKind, RoadLevel, Simulation,
    StructureKind, COLS, MILESTONES, ROWS,
};
use std::ffi::CStr;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MapLayer {
    Main,
    ClanBonds,
    Religion,
    PathsRoads,
    Resources,
    Elevation,
}

impl MapLayer {
    const ALL: [MapLayer; 6] = [
        Self::Main,
        Self::ClanBonds,
        Self::Religion,
        Self::PathsRoads,
        Self::Resources,
        Self::Elevation,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Main => "Main",
            Self::ClanBonds => "Clan Bonds",
            Self::Religion => "Religion (9-Axis)",
            Self::PathsRoads => "Paths/Roads",
            Self::Resources => "Resources",
            Self::Elevation => "Elevation",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InspectorTab {
    Biomes,
    FaithClan,
    MindEra,
    Craft,
    Build,
    Governance,
    Inspect,
}

struct VulkanApp {
    window: Option<Window>,
    vk_state: Option<VkState>,
    sim: Simulation,
    topo_texture_id: Option<egui::TextureId>,

    // Camera & Selection
    sim_speed: u32,
    step_accum: f32,
    last_frame: Instant,
    zoom: f32,
    cam_center_c: f32,
    cam_center_r: f32,
    active_layer: MapLayer,
    active_tab: InspectorTab,
    show_key: bool,
    selected_human_id: u32,
    selected_cell: (i32, i32),
    is_dragging: bool,
    drag_moved: bool,
    last_cursor: Pos2,
}

struct VkState {
    _entry: Entry,
    _instance: Instance,
    surface_loader: khr::surface::Instance,
    surface: vk::SurfaceKHR,
    pdevice: vk::PhysicalDevice,
    device: Device,
    queue: vk::Queue,
    swapchain_loader: khr::swapchain::Device,
    swapchain: vk::SwapchainKHR,
    swapchain_format: vk::Format,
    swapchain_extent: vk::Extent2D,
    swapchain_images: Vec<vk::Image>,
    swapchain_views: Vec<vk::ImageView>,
    command_pool: vk::CommandPool,
    command_buffer: vk::CommandBuffer,
    image_available: vk::Semaphore,
    render_finished: vk::Semaphore,
    in_flight: vk::Fence,
    egui_ctx: egui::Context,
    egui_winit: egui_winit::State,
    egui_renderer: EguiRenderer,
}

impl VkState {
    unsafe fn new(window: &Window) -> Self {
        let entry = unsafe { Entry::load() }.expect("failed to load libvulkan");
        let display_handle = window.display_handle().unwrap().as_raw();
        let window_handle = window.window_handle().unwrap().as_raw();

        let app_info = vk::ApplicationInfo::default()
            .application_name(c"SimPopGame")
            .api_version(vk::API_VERSION_1_3);

        let mut ext_names = ash_window::enumerate_required_extensions(display_handle)
            .unwrap()
            .to_vec();
        ext_names.push(vk::KHR_GET_PHYSICAL_DEVICE_PROPERTIES2_NAME.as_ptr());

        let create_info = vk::InstanceCreateInfo::default()
            .application_info(&app_info)
            .enabled_extension_names(&ext_names);

        let instance = entry.create_instance(&create_info, None).unwrap();
        let surface_loader = khr::surface::Instance::new(&entry, &instance);
        let surface =
            ash_window::create_surface(&entry, &instance, display_handle, window_handle, None)
                .unwrap();

        let pdevices = instance.enumerate_physical_devices().unwrap();
        let (pdevice, q_family) = pdevices
            .into_iter()
            .find_map(|pd| {
                let q_props = instance.get_physical_device_queue_family_properties(pd);
                q_props.iter().enumerate().find_map(|(idx, info)| {
                    let supports_gfx = info.queue_flags.contains(vk::QueueFlags::GRAPHICS);
                    let supports_surf = surface_loader
                        .get_physical_device_surface_support(pd, idx as u32, surface)
                        .unwrap_or(false);
                    if supports_gfx && supports_surf {
                        Some((pd, idx as u32))
                    } else {
                        None
                    }
                })
            })
            .expect("No Vulkan GPU with graphics + surface support found");

        let props = instance.get_physical_device_properties(pdevice);
        let gpu_name = CStr::from_ptr(props.device_name.as_ptr()).to_string_lossy();
        println!("Vulkan GPU active: {gpu_name}");

        let priorities = [1.0_f32];
        let queue_info = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(q_family)
            .queue_priorities(&priorities)];

        let dev_exts = [khr::swapchain::NAME.as_ptr()];
        let mut dyn_rendering =
            vk::PhysicalDeviceDynamicRenderingFeatures::default().dynamic_rendering(true);
        let dev_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue_info)
            .enabled_extension_names(&dev_exts)
            .push_next(&mut dyn_rendering);

        let device = instance.create_device(pdevice, &dev_info, None).unwrap();
        let queue = device.get_device_queue(q_family, 0);

        let swapchain_loader = khr::swapchain::Device::new(&instance, &device);
        let caps = surface_loader
            .get_physical_device_surface_capabilities(pdevice, surface)
            .unwrap();
        let formats = surface_loader
            .get_physical_device_surface_formats(pdevice, surface)
            .unwrap();
        let chosen_fmt = formats
            .iter()
            .find(|f| f.format == vk::Format::B8G8R8A8_UNORM)
            .copied()
            .unwrap_or(formats[0]);

        let size = window.inner_size();
        let extent = vk::Extent2D {
            width: size.width.max(1),
            height: size.height.max(1),
        };

        let sc_info = vk::SwapchainCreateInfoKHR::default()
            .surface(surface)
            .min_image_count((caps.min_image_count + 1).min(caps.max_image_count.max(2)))
            .image_format(chosen_fmt.format)
            .image_color_space(chosen_fmt.color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(caps.current_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true);

        let swapchain = swapchain_loader.create_swapchain(&sc_info, None).unwrap();
        let swapchain_images = swapchain_loader.get_swapchain_images(swapchain).unwrap();
        let swapchain_views: Vec<vk::ImageView> = swapchain_images
            .iter()
            .map(|&img| {
                let view_info = vk::ImageViewCreateInfo::default()
                    .image(img)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(chosen_fmt.format)
                    .subresource_range(vk::ImageSubresourceRange {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        base_mip_level: 0,
                        level_count: 1,
                        base_array_layer: 0,
                        layer_count: 1,
                    });
                device.create_image_view(&view_info, None).unwrap()
            })
            .collect();

        let pool_info = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
            .queue_family_index(q_family);
        let command_pool = device.create_command_pool(&pool_info, None).unwrap();
        let alloc_info = vk::CommandBufferAllocateInfo::default()
            .command_pool(command_pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);
        let command_buffer = device.allocate_command_buffers(&alloc_info).unwrap()[0];

        let sem_info = vk::SemaphoreCreateInfo::default();
        let fence_info = vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);
        let image_available = device.create_semaphore(&sem_info, None).unwrap();
        let render_finished = device.create_semaphore(&sem_info, None).unwrap();
        let in_flight = device.create_fence(&fence_info, None).unwrap();

        let egui_ctx = egui::Context::default();
        let egui_winit = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );

        let egui_renderer = EguiRenderer::with_default_allocator(
            &instance,
            pdevice,
            device.clone(),
            DynamicRendering {
                color_attachment_format: chosen_fmt.format,
                depth_attachment_format: None,
            },
            Options::default(),
        )
        .unwrap();

        Self {
            _entry: entry,
            _instance: instance,
            surface_loader,
            surface,
            pdevice,
            device,
            queue,
            swapchain_loader,
            swapchain,
            swapchain_format: chosen_fmt.format,
            swapchain_extent: extent,
            swapchain_images,
            swapchain_views,
            command_pool,
            command_buffer,
            image_available,
            render_finished,
            in_flight,
            egui_ctx,
            egui_winit,
            egui_renderer,
        }
    }

    unsafe fn recreate_swapchain(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.device.device_wait_idle().unwrap();
        for view in self.swapchain_views.drain(..) {
            self.device.destroy_image_view(view, None);
        }
        self.swapchain_loader
            .destroy_swapchain(self.swapchain, None);

        let caps = self
            .surface_loader
            .get_physical_device_surface_capabilities(self.pdevice, self.surface)
            .unwrap();
        self.swapchain_extent = vk::Extent2D { width, height };

        let sc_info = vk::SwapchainCreateInfoKHR::default()
            .surface(self.surface)
            .min_image_count((caps.min_image_count + 1).min(caps.max_image_count.max(2)))
            .image_format(self.swapchain_format)
            .image_color_space(vk::ColorSpaceKHR::SRGB_NONLINEAR)
            .image_extent(self.swapchain_extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(caps.current_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true);

        self.swapchain = self
            .swapchain_loader
            .create_swapchain(&sc_info, None)
            .unwrap();
        self.swapchain_images = self
            .swapchain_loader
            .get_swapchain_images(self.swapchain)
            .unwrap();
        self.swapchain_views = self
            .swapchain_images
            .iter()
            .map(|&img| {
                let view_info = vk::ImageViewCreateInfo::default()
                    .image(img)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(self.swapchain_format)
                    .subresource_range(vk::ImageSubresourceRange {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        base_mip_level: 0,
                        level_count: 1,
                        base_array_layer: 0,
                        layer_count: 1,
                    });
                self.device.create_image_view(&view_info, None).unwrap()
            })
            .collect();
    }
}

impl VulkanApp {
    fn new() -> Self {
        let sim = Simulation::new(10_000);
        let first_id = sim.humans.ids.first().copied().unwrap_or(1);
        let camp0 = (sim.camps[0].r, sim.camps[0].c);
        Self {
            window: None,
            vk_state: None,
            sim,
            topo_texture_id: None,
            sim_speed: 1,
            step_accum: 0.0,
            last_frame: Instant::now(),
            zoom: 1.5,
            cam_center_c: camp0.1 as f32,
            cam_center_r: camp0.0 as f32,
            active_layer: MapLayer::Main,
            active_tab: InspectorTab::Biomes,
            show_key: false,
            selected_human_id: first_id,
            selected_cell: camp0,
            is_dragging: false,
            drag_moved: false,
            last_cursor: Pos2::ZERO,
        }
    }

    fn build_ui(&mut self, ctx: &egui::Context) {
        // Upload baked 1120x720 topography texture to Vulkan once
        let topo_tex = *self.topo_texture_id.get_or_insert_with(|| {
            let rgba = self.sim.grid.bake_topography_rgba();
            let img = egui::ColorImage::from_rgba_unmultiplied([COLS * 2, ROWS * 2], &rgba);
            let handle = ctx.load_texture("topo_map", img, egui::TextureOptions::LINEAR);
            let id = handle.id();
            std::mem::forget(handle);
            id
        });

        // Top Bar
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Neolithic → Iron Age World");
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "Day {} · {:02}:00 · {} {}",
                        self.sim.day,
                        self.sim.hour,
                        self.sim.culture.current_era.bp(),
                        self.sim.culture.current_era.name()
                    ))
                    .color(Color32::from_rgb(251, 191, 36)),
                );
                ui.label(
                    RichText::new(format!("IQ {}", self.sim.humans.mean_iq()))
                        .color(Color32::from_rgb(56, 189, 248)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("+").clicked() {
                        self.zoom = (self.zoom * 1.35).clamp(1.0, 16.0);
                    }
                    if ui.button(format!("{:.1}x", self.zoom)).clicked() {
                        self.zoom = 1.0;
                        self.cam_center_c = COLS as f32 * 0.5;
                        self.cam_center_r = ROWS as f32 * 0.5;
                    }
                    if ui.button("-").clicked() {
                        self.zoom = (self.zoom / 1.35).clamp(1.0, 16.0);
                    }
                    ui.separator();
                    for (spd, label) in [(4, "4x"), (2, "2x"), (1, "1x"), (0, "Pause")] {
                        if ui.selectable_label(self.sim_speed == spd, label).clicked() {
                            self.sim_speed = spd;
                        }
                    }
                });
            });
        });

        // Bottom Telemetry & Inspector Sheet
        egui::TopBottomPanel::bottom("bottom_sheet")
            .resizable(true)
            .default_height(210.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (tab, label) in [
                        (InspectorTab::Biomes, "Biomes"),
                        (InspectorTab::FaithClan, "Faith/Clan"),
                        (InspectorTab::MindEra, "Mind/Era"),
                        (InspectorTab::Craft, "Craft"),
                        (InspectorTab::Build, "Build"),
                        (InspectorTab::Governance, "Governance"),
                        (InspectorTab::Inspect, "Inspect"),
                    ] {
                        if ui.selectable_label(self.active_tab == tab, label).clicked() {
                            self.active_tab = tab;
                        }
                    }
                });
                ui.separator();

                egui::ScrollArea::vertical().show(ui, |ui| match self.active_tab {
                    InspectorTab::Biomes => {
                        let totals = self.sim.grid.totals();
                        ui.label(format!(
                            "Timber: {} | Reed: {} | Clay: {} | Stone: {} | Freshwater: {} | Discovered: {}/5",
                            totals.timber,
                            totals.reed,
                            totals.clay,
                            totals.stone,
                            totals.water,
                            self.sim.discovery.discovered_resource_count()
                        ));
                        ui.horizontal_wrapped(|ui| {
                            for res in ResourceKind::ALL {
                                let ok = self.sim.discovery.has_resource(res);
                                let col = if ok { Color32::LIGHT_GREEN } else { Color32::GRAY };
                                ui.colored_label(
                                    col,
                                    format!(
                                        "[{}: {}]",
                                        res.label(),
                                        if ok { "Discovered" } else { "Undiscovered" }
                                    ),
                                );
                            }
                        });
                    }
                    InspectorTab::FaithClan => {
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "Clan Folk: {} | Births/Marriages: {}/{} | Mean Piety: {}% | Peace: {}%",
                                self.sim.humans.living(),
                                self.sim.humans.births,
                                self.sim.culture.marriages,
                                self.sim.culture.mean_piety,
                                self.sim.culture.mean_diplomacy
                            ));
                            if ui.button("Hold Sacred Rite (+Piety/Peace)").clicked() {
                                self.sim.hold_sacred_rite();
                            }
                            if ui.button("Elder Peace Council").clicked() {
                                self.sim.hold_elder_council();
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            for f in FaithTradition::ALL {
                                let cnt = self
                                    .sim
                                    .humans
                                    .faith
                                    .iter()
                                    .zip(self.sim.humans.alive.iter())
                                    .filter(|(&x, &a)| a && x == f)
                                    .count();
                                ui.label(format!("• {}: {}", f.label(), cnt));
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            for axis in MoralAxis::ALL {
                                let val = self.sim.culture.axis_averages[axis as usize];
                                let (sin, virtue) = axis.labels();
                                let col = if val <= 0 { Color32::LIGHT_GREEN } else { Color32::LIGHT_RED };
                                ui.colored_label(
                                    col,
                                    format!("{}: {}", if val <= 0 { virtue } else { sin }, val),
                                );
                            }
                        });
                    }
                    InspectorTab::MindEra => {
                        ui.label(format!(
                            "Era: {} | Mean Clan IQ (g): {} | Oral Stories: {} | Milestones: {}/{}",
                            self.sim.culture.current_era.name(),
                            self.sim.humans.mean_iq(),
                            self.sim.culture.stories.len(),
                            self.sim.culture.unlocked_milestones.count_ones(),
                            MILESTONES.len()
                        ));
                        ui.horizontal_wrapped(|ui| {
                            for (idx, m) in MILESTONES.iter().enumerate() {
                                let ok = (self.sim.culture.unlocked_milestones & (1 << idx)) != 0;
                                let col = if ok { Color32::LIGHT_GREEN } else { Color32::GRAY };
                                ui.colored_label(col, format!("[{m}]"));
                            }
                        });
                    }
                    InspectorTab::Craft => {
                        // Living only: corpses keep their gear and last warmth,
                        // so unfiltered counts drift as generations turn over.
                        let tools = self
                            .sim
                            .humans
                            .gear
                            .iter()
                            .zip(self.sim.humans.alive.iter())
                            .filter(|(g, &a)| a && g.tool)
                            .count();
                        let cloaks = self
                            .sim
                            .humans
                            .gear
                            .iter()
                            .zip(self.sim.humans.alive.iter())
                            .filter(|(g, &a)| a && g.cloak)
                            .count();
                        let pottery = self
                            .sim
                            .humans
                            .gear
                            .iter()
                            .zip(self.sim.humans.alive.iter())
                            .filter(|(g, &a)| a && g.pottery)
                            .count();
                        let metal = self
                            .sim
                            .humans
                            .gear
                            .iter()
                            .zip(self.sim.humans.alive.iter())
                            .filter(|(g, &a)| a && g.metal)
                            .count();
                        let mut warmth_sum = 0.0_f32;
                        let mut warmth_n = 0_usize;
                        let mut low_warmth = 0_usize;
                        for (ix, &w) in self.sim.humans.warmth.iter().enumerate() {
                            if self.sim.humans.alive[ix] {
                                warmth_sum += w;
                                warmth_n += 1;
                                if w < 40.0 {
                                    low_warmth += 1;
                                }
                            }
                        }
                        let avg_warmth =
                            if warmth_n > 0 { warmth_sum / warmth_n as f32 } else { 0.0 };
                        ui.label(format!(
                            "Crafted Tools: {tools} | Woven Cloaks: {cloaks} | Fired Pottery: {pottery} | Smelted Metal: {metal} | Avg Warmth {avg_warmth:.0}% | Low Warmth (<40): {low_warmth}"
                        ));
                        ui.horizontal_wrapped(|ui| {
                            for r in RecipeKind::ALL {
                                let ok = self.sim.discovery.has_recipe(r);
                                let col = if ok { Color32::LIGHT_GREEN } else { Color32::GRAY };
                                ui.colored_label(col, format!("[{}]", r.label()));
                            }
                        });
                    }
                    InspectorTab::Build => {
                        ui.label(format!(
                            "Village Structures: {} | Founding Camps: {} | Footpaths/Tracks: {}/{} | Paved Stone Roads: {}",
                            self.sim.grid.structures.len(),
                            self.sim.camps.len(),
                            self.sim.grid.footpath_count,
                            self.sim.grid.track_count,
                            self.sim.grid.stone_road_count
                        ));
                        ui.horizontal_wrapped(|ui| {
                            for b in StructureKind::ALL {
                                let ok = self.sim.discovery.has_blueprint(b);
                                let col = if ok { Color32::LIGHT_GREEN } else { Color32::GRAY };
                                ui.colored_label(col, format!("[{}]", b.label()));
                            }
                        });
                    }
                    InspectorTab::Governance => {
                        // Governance is the failure branch everything else hangs
                        // from. Mirrors the headless report's governance section
                        // so the observer sees the same truth the tools binary prints.
                        ui.label(format!(
                            "Governance ({} camps) — collapse is the failure branch of governance",
                            self.sim.camp_governance.len()
                        ));
                        for camp_id in 0..self.sim.camp_governance.len() {
                            let gov = &self.sim.camp_governance[camp_id];
                            let collapsed = self.sim.camp_collapse[camp_id].is_some();
                            let holder = gov
                                .holder
                                .and_then(|h| self.sim.humans.index_of(h))
                                .map(|ix| self.sim.humans.names[ix].clone())
                                .unwrap_or_else(|| "none".to_string());
                            let stress = &self.sim.camp_stress[camp_id];
                            let mut parts: Vec<String> = Vec::new();
                            if stress.raiding {
                                parts.push("raided".to_string());
                            }
                            if stress.sick > 0 {
                                parts.push(format!("{} sick", stress.sick));
                            }
                            if stress.crowded {
                                parts.push("crowded".to_string());
                            }
                            let stress_str = if parts.is_empty() {
                                "calm".to_string()
                            } else {
                                parts.join(", ")
                            };
                            let col = if collapsed {
                                Color32::GRAY
                            } else if gov.legitimacy < sim_core::LEGITIMACY_CRISIS_THRESHOLD {
                                Color32::LIGHT_RED
                            } else if gov.legitimacy < 55.0 {
                                // 55.0 is the private LEGITIMACY_BASELINE in collapse.rs.
                                Color32::from_rgb(250, 204, 21)
                            } else {
                                Color32::LIGHT_GREEN
                            };
                            ui.colored_label(
                                col,
                                format!(
                                    "camp {}: {} | legitimacy {:.1} | holder {} | crisis {}h | reformed: {} | collapsed: {} | stress: {}",
                                    camp_id,
                                    gov.form.label(),
                                    gov.legitimacy,
                                    holder,
                                    gov.crisis_hours,
                                    gov.reformed,
                                    collapsed,
                                    stress_str
                                ),
                            );
                        }
                    }
                    InspectorTab::Inspect => {
                        if let Some(idx) = self
                            .sim
                            .humans
                            .index_of(self.selected_human_id)
                            .filter(|&ix| self.sim.humans.alive[ix])
                        {
                            let r = self.sim.humans.r[idx];
                            let c = self.sim.humans.c[idx];
                            let cell_idx = sim_core::WorldGrid::idx(r, c);
                            let elev_pct = (self.sim.grid.elevation[cell_idx] * 100.0).round() as i32;
                            let slope = self.sim.grid.slope_deg[cell_idx];
                            let faction = self.sim.camps[self.sim.humans.camp_id[idx]].faction.name;
                            let (trait_name, trait_val) = self.sim.humans.morals[idx].top_trait();
                            let iq = self.sim.humans.iq[idx];

                            ui.label(format!(
                                "Cell ({r}, {c}) · Elev {elev_pct}% · Slope {slope:.1}°"
                            ));
                            ui.label(format!(
                                "{} (Age {} · {} · Camp #{}) — {}",
                                self.sim.humans.names[idx],
                                self.sim.humans.age_years[idx],
                                faction,
                                self.sim.humans.camp_id[idx] + 1,
                                self.sim.humans.action[idx].label()
                            ));
                            ui.label(format!(
                                "Rep {}% · Faith: {} · Piety {}% · Top Trait: {} ({:+}) · IQ g={} (V:{} P:{} W:{} S:{}) · Kcal {:.0} · Hydro {:.0}% · Warmth {:.0}%",
                                self.sim.humans.reputation[idx],
                                self.sim.humans.faith[idx].label(),
                                self.sim.humans.piety[idx],
                                trait_name,
                                trait_val,
                                iq.g, iq.v, iq.p, iq.w, iq.s,
                                self.sim.humans.kcal[idx],
                                self.sim.humans.hydration[idx],
                                self.sim.humans.warmth[idx]
                            ));
                        } else if self.sim.humans.index_of(self.selected_human_id).is_some() {
                            ui.label("The selected human has passed away.");
                        }
                        ui.horizontal_wrapped(|ui| {
                            let living: Vec<usize> = (0..self.sim.humans.len())
                                .filter(|&ix| self.sim.humans.alive[ix])
                                .take(16)
                                .collect();
                            for i in living {
                                let id = self.sim.humans.ids[i];
                                let label = format!(
                                    "{} ({})",
                                    self.sim.humans.names[i], self.sim.humans.age_years[i]
                                );
                                if ui.button(label).clicked() {
                                    self.selected_human_id = id;
                                    self.cam_center_c = self.sim.humans.c[i] as f32;
                                    self.cam_center_r = self.sim.humans.r[i] as f32;
                                    self.selected_cell = (self.sim.humans.r[i], self.sim.humans.c[i]);
                                    self.zoom = self.zoom.max(3.5);
                                }
                            }
                        });
                    }
                });
            });

        // Central Interactive Map Viewport
        egui::CentralPanel::default().show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
            let painter = ui.painter_at(rect);

            painter.rect_filled(rect, 0.0, Color32::from_rgb(4, 7, 14));

            let base_scale =
                (rect.width() / COLS as f32).min(rect.height() / ROWS as f32) * self.zoom;

            // Pan & Tap Selection
            if response.dragged() {
                let delta = response.drag_delta();
                self.cam_center_c =
                    (self.cam_center_c - delta.x / base_scale).clamp(0.0, COLS as f32 - 1.0);
                self.cam_center_r =
                    (self.cam_center_r - delta.y / base_scale).clamp(0.0, ROWS as f32 - 1.0);
            }
            if response.clicked() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let tap_c =
                        (self.cam_center_c + (pos.x - rect.center().x) / base_scale).round() as i32;
                    let tap_r =
                        (self.cam_center_r + (pos.y - rect.center().y) / base_scale).round() as i32;
                    if (0..ROWS as i32).contains(&tap_r) && (0..COLS as i32).contains(&tap_c) {
                        self.selected_cell = (tap_r, tap_c);
                        let mut best_dist = 8.0_f32;
                        for i in 0..self.sim.humans.len() {
                            if !self.sim.humans.alive[i] {
                                continue;
                            }
                            let d = ((self.sim.humans.r[i] - tap_r) as f32)
                                .hypot((self.sim.humans.c[i] - tap_c) as f32);
                            if d < best_dist {
                                best_dist = d;
                                self.selected_human_id = self.sim.humans.ids[i];
                            }
                        }
                    }
                }
            }

            let cam_c = self.cam_center_c;
            let cam_r = self.cam_center_r;
            let to_screen = |c: f32, r: f32| -> Pos2 {
                Pos2::new(
                    rect.center().x + (c - cam_c) * base_scale,
                    rect.center().y + (r - cam_r) * base_scale,
                )
            };

            // 1. Pre-baked Topography Quad
            let map_min = to_screen(0.0, 0.0);
            let map_max = to_screen(COLS as f32, ROWS as f32);
            painter.image(
                topo_tex,
                Rect::from_min_max(map_min, map_max),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );

            // Visible cell window
            let half_cols = (rect.width() / base_scale) * 0.55;
            let half_rows = (rect.height() / base_scale) * 0.55;
            let c_min = (self.cam_center_c - half_cols).floor().max(0.0) as usize;
            let c_max = (self.cam_center_c + half_cols)
                .ceil()
                .min((COLS - 1) as f32) as usize;
            let r_min = (self.cam_center_r - half_rows).floor().max(0.0) as usize;
            let r_max = (self.cam_center_r + half_rows)
                .ceil()
                .min((ROWS - 1) as f32) as usize;

            // 2. Footpaths, Dirt Tracks & Stone Roads
            for r in r_min..=r_max {
                let row_off = r * COLS;
                for c in c_min..=c_max {
                    let lvl = self.sim.grid.road_level[row_off + c];
                    if lvl == RoadLevel::None {
                        continue;
                    }
                    let (half, col) = match lvl {
                        RoadLevel::Footpath => {
                            (0.25, Color32::from_rgba_unmultiplied(180, 145, 102, 165))
                        }
                        RoadLevel::Track => {
                            (0.38, Color32::from_rgba_unmultiplied(214, 182, 134, 210))
                        }
                        RoadLevel::StoneRoad => (0.45, Color32::from_rgb(203, 213, 225)),
                        RoadLevel::None => unreachable!(),
                    };
                    let p0 = to_screen(c as f32 - half, r as f32 - half);
                    let p1 = to_screen(c as f32 + half, r as f32 + half);
                    painter.rect_filled(Rect::from_min_max(p0, p1), 0.0, col);
                }
            }

            // 3. Optional Solo Map Filters
            match self.active_layer {
                MapLayer::Resources => {
                    for r in (r_min..=r_max).step_by(2) {
                        for c in (c_min..=c_max).step_by(2) {
                            let idx = r * COLS + c;
                            let col = if self.sim.grid.stone[idx] > 0.45 {
                                Some(Color32::from_rgba_unmultiplied(226, 232, 240, 140))
                            } else if self.sim.grid.clay[idx] > 0.55 {
                                Some(Color32::from_rgba_unmultiplied(249, 115, 22, 115))
                            } else {
                                None
                            };
                            if let Some(col) = col {
                                painter.rect_filled(
                                    Rect::from_min_max(
                                        to_screen(c as f32, r as f32),
                                        to_screen(c as f32 + 1.8, r as f32 + 1.8),
                                    ),
                                    0.0,
                                    col,
                                );
                            }
                        }
                    }
                }
                MapLayer::Elevation => {
                    for r in (r_min..=r_max).step_by(3) {
                        for c in (c_min..=c_max).step_by(3) {
                            let el = self.sim.grid.elevation[r * COLS + c];
                            let alpha = (el * 140.0) as u8;
                            painter.rect_filled(
                                Rect::from_min_max(
                                    to_screen(c as f32, r as f32),
                                    to_screen(c as f32 + 2.8, r as f32 + 2.8),
                                ),
                                0.0,
                                Color32::from_rgba_unmultiplied(56, 189, 248, alpha),
                            );
                        }
                    }
                }
                _ => {}
            }

            // 4a. Ruins of collapsed camps: physical remnants, faded by decay
            // integrity so the viewer can read how long a site has been dead.
            for ru in &self.sim.grid.ruins {
                let pos = to_screen(ru.c as f32, ru.r as f32);
                let alpha = (ru.integrity.clamp(0.0, 1.0) * 210.0) as u8;
                painter.circle_filled(
                    pos,
                    (0.55 * base_scale).max(2.0),
                    Color32::from_rgba_unmultiplied(100, 116, 139, alpha),
                );
            }

            // 4. Village Structures
            for st in &self.sim.grid.structures {
                let pos = to_screen(st.c as f32, st.r as f32);
                let col = match st.kind {
                    StructureKind::Hearth => Color32::from_rgb(251, 146, 60),
                    StructureKind::Cistern => Color32::from_rgb(56, 189, 248),
                    StructureKind::MilletPlot => Color32::from_rgb(163, 230, 53),
                    StructureKind::StandingStone => Color32::from_rgb(203, 213, 225),
                    StructureKind::Kiln => Color32::from_rgb(239, 68, 68),
                    StructureKind::Shelter => Color32::from_rgb(251, 191, 36),
                };
                painter.circle_filled(pos, (0.75 * base_scale).max(2.5), col);
            }

            // 5. Wild Fauna
            for i in 0..self.sim.fauna.ids.len() {
                let pos = to_screen(self.sim.fauna.c[i] as f32, self.sim.fauna.r[i] as f32);
                let col = match self.sim.fauna.kind[i] {
                    FaunaKind::Bee => Color32::from_rgb(250, 204, 21),
                    FaunaKind::Aurochs => Color32::from_rgb(180, 83, 9),
                };
                painter.circle_filled(pos, (0.5 * base_scale).max(2.0), col);
            }

            // 6. Clan Bond Tethers (only on Clan Bonds layer)
            if self.active_layer == MapLayer::ClanBonds {
                for i in 0..self.sim.humans.len() {
                    if !self.sim.humans.alive[i] {
                        continue;
                    }
                    let id_i = self.sim.humans.ids[i];
                    let p_i = to_screen(self.sim.humans.c[i] as f32, self.sim.humans.r[i] as f32);
                    for (&peer_id, bond) in &self.sim.humans.bonds[i] {
                        if peer_id <= id_i {
                            continue;
                        }
                        if let Some(j) = self
                            .sim
                            .humans
                            .index_of(peer_id)
                            .filter(|&ix| self.sim.humans.alive[ix])
                        {
                            let col = if bond.kin || self.sim.humans.spouse_id[i] == Some(peer_id) {
                                Some(Color32::from_rgba_unmultiplied(251, 191, 36, 190))
                            } else if bond.rival {
                                Some(Color32::from_rgba_unmultiplied(244, 63, 94, 200))
                            } else if bond.trust >= 70.0 {
                                Some(Color32::from_rgba_unmultiplied(244, 114, 182, 120))
                            } else {
                                None
                            };
                            if let Some(col) = col {
                                let p_j = to_screen(
                                    self.sim.humans.c[j] as f32,
                                    self.sim.humans.r[j] as f32,
                                );
                                painter.line_segment([p_i, p_j], Stroke::new(1.5_f32, col));
                            }
                        }
                    }
                }
            }

            // 7. Humanoid Figures — the living only. Corpses occupy a SoA slot
            // for index stability but must not be drawn as villagers.
            for i in 0..self.sim.humans.len() {
                if !self.sim.humans.alive[i] {
                    continue;
                }
                let id = self.sim.humans.ids[i];
                let pos = to_screen(self.sim.humans.c[i] as f32, self.sim.humans.r[i] as f32);
                let radius = (0.75 * base_scale).max(3.0);

                if id == self.selected_human_id {
                    painter.circle_stroke(pos, radius * 1.8, Stroke::new(1.5_f32, Color32::WHITE));
                }

                let [r, g, b, a] = if self.active_layer == MapLayer::Religion {
                    let p = self.sim.humans.piety[i];
                    [255 - p * 2, p * 2, 180, 255]
                } else {
                    self.sim.camps[self.sim.humans.camp_id[i]]
                        .faction
                        .color_rgba
                };
                painter.circle_filled(pos, radius, Color32::from_rgba_unmultiplied(r, g, b, a));
            }

            // Floating Top-Left HUD & Solo Layer Strip
            egui::Area::new(egui::Id::new("map_hud"))
                .fixed_pos(rect.min + Vec2::new(10.0, 10.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Key").clicked() {
                            self.show_key = !self.show_key;
                        }
                        let c_idx =
                            sim_core::WorldGrid::idx(self.selected_cell.0, self.selected_cell.1);
                        let temp = self.sim.grid.temp_field[c_idx];
                        ui.label(format!(
                            "Day {} · {:02}:00 · {:.1}°C",
                            self.sim.day, self.sim.hour, temp
                        ));
                    });
                    ui.horizontal(|ui| {
                        ui.label(format!("whispers left: {}", self.sim.whisper_budget));
                        if let Some(idx) = self
                            .sim
                            .humans
                            .index_of(self.selected_human_id)
                            .filter(|&ix| self.sim.humans.alive[ix])
                        {
                            let id = self.sim.humans.ids[idx];
                            // The god is unseen until believed: a whisper reaches a
                            // camp only through the seer of a camp with organized
                            // faith (goals.md "Player role"). Before a camp is
                            // organized the god is silent, so say so instead of
                            // showing buttons that would do nothing.
                            let god_can_be_heard =
                                self.sim.seer_of(self.sim.humans.camp_id[idx]).is_some();
                            if !god_can_be_heard {
                                ui.label(
                                    "The god is silent: no seer can hear you until a camp reaches organized faith.",
                                );
                            }
                            if god_can_be_heard && ui.button("Whisper: quiet honor").clicked() {
                                self.sim
                                    .apply_whisper(sim_core::WhisperKind::QuietHonor, id, id);
                            }
                            if god_can_be_heard && ui.button("Whisper: steady counsel").clicked() {
                                self.sim.apply_whisper(
                                    sim_core::WhisperKind::SteadyCounsel,
                                    id,
                                    id,
                                );
                            }
                            // Encouraged kinship nudges one *existing* bond:
                            // prefer the spouse, else the strongest-trust bond.
                            let partner = self.sim.humans.spouse_id[idx].or_else(|| {
                                let mut best: Option<(f32, u32)> = None;
                                for (&peer_id, bond) in self.sim.humans.bonds[idx].iter() {
                                    let peer_alive = self
                                        .sim
                                        .humans
                                        .index_of(peer_id)
                                        .map(|ix| self.sim.humans.alive[ix])
                                        .unwrap_or(false);
                                    if peer_alive && best.is_none_or(|(t, _)| bond.trust > t) {
                                        best = Some((bond.trust, peer_id));
                                    }
                                }
                                best.map(|(_, pid)| pid)
                            });
                            if let Some(peer_id) = partner {
                                if god_can_be_heard
                                    && ui.button("Whisper: encourage kinship").clicked()
                                {
                                    self.sim.apply_whisper(
                                        sim_core::WhisperKind::EncourageKinship,
                                        id,
                                        peer_id,
                                    );
                                }
                            }
                        }
                    });
                    if self.show_key {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.label("• Clan Folk (Faction Tunic)");
                            ui.label("• Wild Fauna (Aurochs / Bees)");
                            ui.label("• Village Hearth / Hut / Kiln");
                            ui.label("• Ruins of collapsed camps (faded by decay)");
                            ui.label("• Footpath → Dirt Track → Stone Road");
                        });
                    }
                });

            egui::Area::new(egui::Id::new("layer_strip"))
                .fixed_pos(Pos2::new(rect.min.x + 10.0, rect.max.y - 34.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        for layer in MapLayer::ALL {
                            if ui
                                .selectable_label(self.active_layer == layer, layer.label())
                                .clicked()
                            {
                                self.active_layer = layer;
                            }
                        }
                    });
                });
        });
    }
}

impl ApplicationHandler for VulkanApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let attrs = WindowAttributes::default()
                .with_title("Neolithic to Iron Age - 201,600-Cell Embodied Civilization Simulation")
                .with_inner_size(winit::dpi::LogicalSize::new(1440.0, 900.0));
            let window = event_loop.create_window(attrs).unwrap();
            let vk_state = unsafe { VkState::new(&window) };
            self.window = Some(window);
            self.vk_state = Some(vk_state);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(vk) = self.vk_state.as_mut() else {
            return;
        };
        let Some(window) = self.window.as_ref() else {
            return;
        };

        let _ = vk.egui_winit.on_window_event(window, &event);

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => unsafe {
                vk.recreate_swapchain(size.width, size.height);
            },
            WindowEvent::MouseWheel { delta, .. } => {
                let scroll_y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(pos) => pos.y as f32 * 0.05,
                };
                let factor = if scroll_y > 0.0 { 1.25 } else { 0.8 };
                self.zoom = (self.zoom * factor).clamp(1.0, 16.0);
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                self.is_dragging = state == ElementState::Pressed;
                if !self.is_dragging {
                    self.drag_moved = false;
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let pos = Pos2::new(position.x as f32, position.y as f32);
                if self.is_dragging && (pos - self.last_cursor).length() > 4.0 {
                    self.drag_moved = true;
                }
                self.last_cursor = pos;
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = (now - self.last_frame).as_secs_f32().min(0.1);
                self.last_frame = now;

                if self.sim_speed > 0 {
                    self.step_accum += dt * self.sim_speed as f32 * 2.5;
                    while self.step_accum >= 1.0 {
                        self.step_accum -= 1.0;
                        self.sim.step_hour();
                    }
                }

                let raw_input = vk.egui_winit.take_egui_input(window);
                let ctx = vk.egui_ctx.clone();
                let full_output = ctx.run(raw_input, |ctx| self.build_ui(ctx));
                let vk = self.vk_state.as_mut().unwrap();
                let window = self.window.as_ref().unwrap();
                vk.egui_winit
                    .handle_platform_output(window, full_output.platform_output);

                let clipped_primitives = vk
                    .egui_ctx
                    .tessellate(full_output.shapes, full_output.pixels_per_point);

                unsafe {
                    vk.device
                        .wait_for_fences(&[vk.in_flight], true, u64::MAX)
                        .unwrap();
                    vk.device.reset_fences(&[vk.in_flight]).unwrap();

                    let (img_idx, _) = vk
                        .swapchain_loader
                        .acquire_next_image(
                            vk.swapchain,
                            u64::MAX,
                            vk.image_available,
                            vk::Fence::null(),
                        )
                        .unwrap();

                    vk.egui_renderer
                        .set_textures(vk.queue, vk.command_pool, &full_output.textures_delta.set)
                        .unwrap();

                    vk.device
                        .reset_command_buffer(
                            vk.command_buffer,
                            vk::CommandBufferResetFlags::empty(),
                        )
                        .unwrap();
                    vk.device
                        .begin_command_buffer(
                            vk.command_buffer,
                            &vk::CommandBufferBeginInfo::default()
                                .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                        )
                        .unwrap();

                    // Transition swapchain image to COLOR_ATTACHMENT_OPTIMAL
                    let barrier_to_attach = vk::ImageMemoryBarrier::default()
                        .old_layout(vk::ImageLayout::UNDEFINED)
                        .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .image(vk.swapchain_images[img_idx as usize])
                        .subresource_range(vk::ImageSubresourceRange {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            base_mip_level: 0,
                            level_count: 1,
                            base_array_layer: 0,
                            layer_count: 1,
                        })
                        .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE);

                    vk.device.cmd_pipeline_barrier(
                        vk.command_buffer,
                        vk::PipelineStageFlags::TOP_OF_PIPE,
                        vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                        vk::DependencyFlags::empty(),
                        &[],
                        &[],
                        &[barrier_to_attach],
                    );

                    let color_attach = [vk::RenderingAttachmentInfo::default()
                        .image_view(vk.swapchain_views[img_idx as usize])
                        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .load_op(vk::AttachmentLoadOp::CLEAR)
                        .store_op(vk::AttachmentStoreOp::STORE)
                        .clear_value(vk::ClearValue {
                            color: vk::ClearColorValue {
                                float32: [0.015, 0.027, 0.055, 1.0],
                            },
                        })];

                    let render_info = vk::RenderingInfo::default()
                        .render_area(vk::Rect2D {
                            offset: vk::Offset2D { x: 0, y: 0 },
                            extent: vk.swapchain_extent,
                        })
                        .layer_count(1)
                        .color_attachments(&color_attach);

                    vk.device
                        .cmd_begin_rendering(vk.command_buffer, &render_info);
                    vk.egui_renderer
                        .cmd_draw(
                            vk.command_buffer,
                            vk.swapchain_extent,
                            full_output.pixels_per_point,
                            &clipped_primitives,
                        )
                        .unwrap();
                    vk.device.cmd_end_rendering(vk.command_buffer);

                    // Transition to PRESENT_SRC_KHR
                    let barrier_to_present = vk::ImageMemoryBarrier::default()
                        .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
                        .image(vk.swapchain_images[img_idx as usize])
                        .subresource_range(vk::ImageSubresourceRange {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            base_mip_level: 0,
                            level_count: 1,
                            base_array_layer: 0,
                            layer_count: 1,
                        })
                        .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE);

                    vk.device.cmd_pipeline_barrier(
                        vk.command_buffer,
                        vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                        vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                        vk::DependencyFlags::empty(),
                        &[],
                        &[],
                        &[barrier_to_present],
                    );

                    vk.device.end_command_buffer(vk.command_buffer).unwrap();

                    let wait_sems = [vk.image_available];
                    let signal_sems = [vk.render_finished];
                    let wait_stages = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
                    let cmd_bufs = [vk.command_buffer];
                    let submit_info = [vk::SubmitInfo::default()
                        .wait_semaphores(&wait_sems)
                        .wait_dst_stage_mask(&wait_stages)
                        .command_buffers(&cmd_bufs)
                        .signal_semaphores(&signal_sems)];

                    vk.device
                        .queue_submit(vk.queue, &submit_info, vk.in_flight)
                        .unwrap();

                    let swapchains = [vk.swapchain];
                    let image_indices = [img_idx];
                    let present_info = vk::PresentInfoKHR::default()
                        .wait_semaphores(&signal_sems)
                        .swapchains(&swapchains)
                        .image_indices(&image_indices);
                    let _ = vk.swapchain_loader.queue_present(vk.queue, &present_info);

                    vk.egui_renderer
                        .free_textures(&full_output.textures_delta.free)
                        .unwrap();
                }

                window.request_redraw();
            }
            _ => {}
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().unwrap();
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = VulkanApp::new();
    event_loop.run_app(&mut app).unwrap();
}
