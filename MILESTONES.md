# ViberRail Milestones

## M1: Camera + Grid (Week 1-2)
- [x] Workspace setup with all crate stubs
- [x] Orthographic isometric camera: WASD pan, scroll zoom, Q/E rotate
- [x] Flat green terrain plane
- [x] Grid overlay via Bevy Gizmos
- [x] Mouse raycast to grid cell, highlight hovered cell
- **Test**: Run game, move camera, see highlighted grid cell

## M2: Tracks + Train (Week 3-5)
- [x] Click to place track segments (auto-connect to neighbors)
- [x] Track types: straight, curve, auto-detected from neighbor layout
- [x] TrackGraph resource with adjacency, rebuilt on placement events
- [x] Track removal (right-click / demolish mode)
- [x] Spawn a train: colored box that follows connected track at constant speed
- [x] Handle dead ends (stop), curves (interpolate)
- **Test**: Place a loop of track, spawn train, watch it drive in circles

## M3: Stations + Cargo (Week 6-8)
- [x] Place stations on track segments
- [x] Route system: assign train a list of station stops
- [x] A* pathfinding on TrackGraph
- [x] Trains stop at stations, wait N seconds, proceed
- [x] Basic cargo: stations generate passengers over time, trains pick up and deliver
- [x] Simple toolbar UI: Track / Station / Select mode buttons
- **Test**: Two stations, one train shuttling passengers between them

## M4: Money + Towns + Industries (Week 9-11)
- [x] PlayerWallet resource, starting capital 10,000
- [x] Track/station placement costs money; deliveries earn money (distance-based)
- [x] Town entities with demands (passengers, food, goods)
- [x] Industry entities producing raw materials (farm->grain, mine->coal+iron)
- [x] Industries output cargo to nearest station in range
- [x] HUD: money display, cargo list at selected station
- **Test**: Connect mine to town, run train, watch money increase

## M5: Procedural Terrain (Week 12-14)
- [x] Noise-based heightmap (Perlin/Simplex-like value noise)
- [x] Biomes from height+moisture: water, grass, forest, mountain, sand
- [x] Chunked terrain mesh with per-vertex biome colors, flat shading
- [x] Instanced low-poly trees on forest cells
- [x] Water as flat blue quads at sea level
- [ ] Procedural town/industry placement on suitable terrain
- [x] Track follows terrain Y, costs more on slopes, blocked by water/steep
- **Test**: Generate map with varied terrain, towns at reasonable spots

## M6: Signals + Multiple Trains (Week 15-18)
- [ ] Junction track pieces (3-way, crossing)
- [ ] Block signals: divide track into blocks, red if occupied
- [ ] Trains stop at red signals, proceed on green
- [ ] Path signals for junctions (reserve path through)
- [ ] Multiple trains with independent routes
- [ ] Train purchasing UI: buy locomotives + cargo car types
- **Test**: 3-4 trains on a network with junctions, no collisions

## M7: Town Growth + Resource Chains (Week 19-21)
- [ ] Town population changes based on delivery satisfaction over time
- [ ] Growing towns spawn building entities, shrinking towns despawn
- [ ] Full resource chains: Farm->Grain->FoodPlant->Food->Town, Mine->Iron->Factory->Goods->Town
- [ ] Industries require input deliveries to produce
- [ ] Financial summary UI: per-route income, profit/loss
- **Test**: Serve town well -> it grows. Build multi-step supply chains.

## M8: Polish (Week 22-24)
- [ ] Main menu (new game with seed, load, settings)
- [ ] Save/load via serde (JSON)
- [ ] Detail panels: station, train, town, financial overview
- [ ] Mini-map
- [ ] Sound effects + ambient music
- [ ] Day/night cycle (rotating directional light)
- [ ] Train smoke particles
- **Test**: Full gameplay loop from new game through profitable network
