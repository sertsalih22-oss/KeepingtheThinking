use core::time;

use bevy::prelude::*;
use crate::colliders::MovementWorld;

pub const TILE: f32 = 16.0;

// Zıplamanın tasarım düğmeleri: yükseklik ve tepeye çıkış süresi. Yerçekimi ve
// kalkış hızı bunlardan türetilir, elle girilmez.
// 64 Hz'te adım adım integrasyon tepeyi yaklaşık %6 alçaltır: 3.3 tile hedefi
// oyunda yaklaşık 3.1 tile verir (3 tile'lık bloğa basılır, 7 tile'lık tavana değmez).
pub const JUMP_HEIGHT: f32 = 3.3 * TILE;
// Gövde (sprite) 2x4 tile, çarpışma kutusu 1.6x3.8 tile.
pub const PLAYER_BODY_SIZE: Vec2 = Vec2::new(2.0 * TILE, 4.0 * TILE);
pub const PLAYER_HALF_SIZE: Vec2 = Vec2::new(0.8 * TILE, 1.9 * TILE);
pub const JUMP_TIME_TO_APEX: f32 = 0.27;
// Değişken zıplama: yükselirken tuş bırakıldıysa yerçekiminin çarpıldığı katsayı.
// 3,0 oyunda denenerek seçildi (26 Aralık 2026). En hızlı dokunuş 1,16 karo; 3,16'nın üstünde 1,11'in altına iner.
pub const JUMP_CUT_GRAVITY: f32 = 3.0;
// Zıplama tuşları.
pub const JUMP_KEYS: [KeyCode; 3] = [KeyCode::Space, KeyCode::ArrowUp, KeyCode::KeyW];
// Aşağı + zıplama ile platformdan inerken platformların yok sayıldığı süre (sn).
pub const DROP_THROUGH_TIME: f32 = 0.15;

// Kenara tutunma düğmeleri.
// Kenarın üst yüzeyi ayakların en fazla bu kadar yukarısındaysa yakalanır (göğüs hizası).
pub const LEDGE_MAX_RISE: f32 = 3.0 * TILE;
// Oyuncunun ön yüzü ile kenar arasındaki en büyük yatay boşluk (px).
pub const LEDGE_GRAB_REACH: f32 = 2.0;
// Yakalamadan üstte ayakta durmaya kadar geçen süre (sn).
pub const LEDGE_CLIMB_TIME: f32 = 0.3;
// Tırmanış kesildikten sonra yeniden tutunmanın yasak olduğu süre (sn).
pub const LEDGE_LOCKOUT_TIME: f32 = 0.3;

// Yuvarlanma (roll) düğmeleri: mesafe ve süre. Hız bunlardan türetilir, elle girilmez.
pub const ROLL_DISTANCE: f32 = 5.0 * TILE;
pub const ROLL_TIME: f32 = 0.35;
pub const ROLL_SPEED: f32 = ROLL_DISTANCE / ROLL_TIME;
// Yuvarlanırken çarpışma kutusu 1.6x1.8 tile: ayaktaki oyuncunun (3.8 tile)
// sığmadığı 2 tile'lık boşluktan geçer.
pub const ROLL_HALF_SIZE: Vec2 = Vec2::new(0.8 * TILE, 0.9 * TILE);
// Ayağa kalktıktan sonra yeniden yuvarlanmanın yasak olduğu süre (sn).
pub const ROLL_COOLDOWN: f32 = 0.3;
// Tuşa erken basılırsa isteğin bekletildiği süre (sn).
pub const ROLL_BUFFER_TIME: f32 = 0.1;

// Merdiven düğmeleri.
// Tırmanma hızı: 6 tile/sn (yürüme hızıyla aynı; 64 Hz'te adım başına 1.5 px).
pub const LADDER_CLIMB_SPEED: f32 = 6.0 * TILE;
// Merdivenin üstünde dururken aşağı basılınca ayakların altında merdiven aranan
// şeridin kalınlığı (px).
pub const LADDER_FOOT_REACH: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roll {
    // -1 sol, +1 sağ. Başlangıçta kilitlenir, yuvarlanırken değişmez.
    pub dir: f32,
    pub elapsed: f32,
    // Yuvarlanma başlamadan önceki kutu: ayağa kalkarken buna dönülür.
    pub stand_half_size: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LedgeClimb {
    pub from: Vec2,
    pub to: Vec2,
    pub elapsed: f32,
}

impl LedgeClimb {
    // Önce dikey, sonra yatay (L yolu): oyuncu köşenin içinden geçmez.
    pub fn position(&self) -> Vec2 {
        let rise = self.to.y - self.from.y;
        let run = self.to.x - self.from.x;
        let total = rise.abs() + run.abs();
        if total <= 0.0 {
            return self.to;
        }
        let travelled = (self.elapsed / LEDGE_CLIMB_TIME).clamp(0.0, 1.0) * total;
        if travelled < rise.abs() {
            Vec2::new(self.from.x, self.from.y + travelled * rise.signum())
        } else {
            Vec2::new(
                self.from.x + (travelled - rise.abs()) * run.signum(),
                self.to.y,
            )
        }
    }

    pub fn is_finished(&self) -> bool {
        self.elapsed >= LEDGE_CLIMB_TIME
    }
}

// Süren bir zıplama. Yerden ya da merdivenden kalkışta açılır; tepede, yere inişte, merdivene
// tutununca ve kenara tırmanınca kapanır.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Jump {
    // Bu zıplamada zıplama tuşu bırakıldı mı. Bir kez açılır, zıplama bitene kadar kapanmaz.
    pub released: bool,
}

// find_ladder'ın sonucu: kutunun değdiği merdiven sütunu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LadderContact {
    // Sütunun merkez x'i: tırmanan oyuncu buraya hizalanır.
    pub center_x: f32,
    // Sütunun kesintisiz devam ettiği en üst karonun üst kenarı (dünya y'si).
    pub top: f32,
}

// rect_is_free'nin kutuyu her kenardan daralttığı pay (px): bu kadar yakın duran ya da
// bu kadar az iç içe geçen iki kutu "çakışmıyor" sayılır.
pub const CONTACT_SKIN: f32 = 0.1;

// `center` merkezli kutu hiçbir engelle çakışmıyorsa true. Kenar kenara temas çakışma sayılmaz.
pub fn rect_is_free(center: Vec2, half_size: Vec2, blocking: &[Rect]) -> bool {
    let probe = Rect::from_center_half_size(center, half_size - Vec2::splat(CONTACT_SKIN));
    blocking.iter().all(|b| probe.intersect(*b).is_empty())
}

pub fn find_ledge_target(
    pos: Vec2,
    half_size: Vec2,
    facing: f32,
    grabbable: &[Rect],
    blocking: &[Rect],
) -> Option<Vec2> {
    // =========================================================================
    // 🎯 [GÖREV: Kenara Tutunma / Kenar Arama - MUSTAFA'NIN SAHASI]
    // Girdi: pos (oyuncu merkezi), half_size, facing (-1 sol, +1 sağ, 0 yok),
    //        grabbable (tutunulabilen karolar), blocking (engeller)
    // Kural: Oyuncunun yakalayabileceği kenarın ÜSTÜNDE duracağı merkez konumu döndür.
    // 0. facing 0 ise None.
    // 1. Yatay: karonun oyuncuya bakan kenarı ile oyuncunun ön yüzü arasındaki boşluk
    //    (bakış yönünde ölçülür) -half_size.x ile LEDGE_GRAB_REACH arasında olmalı.
    // 2. Dikey: karonun üstü ayaklardan yukarıda (> 0) ve en fazla LEDGE_MAX_RISE yukarıda.
    // 3. Hedef: x = bakan kenar + facing * half_size.x, y = karonun üstü + half_size.y.
    // 4. Hedefte yer olmalı: rect_is_free(hedef, half_size, blocking).
    // 5. Yol açık olmalı: oyuncunun kendi sütununda hedef yüksekliği de boş olmalı:
    //    rect_is_free((pos.x, hedef.y), half_size, blocking).
    // 6. Birden fazla aday varsa en alçak hedefi (en küçük y) seç. Aday yoksa None.
    // =========================================================================
    if facing == 0.0 {
        return None;
    }
    let feet = pos.y - half_size.y;
    let side = pos.x + facing * half_size.x;
    let mut best: Option<Vec2> = None;
    for tile in grabbable {
        let near_edge = if facing > 0.0 { tile.min.x } else { tile.max.x };
        let gap = (near_edge - side) * facing;
        if gap < -half_size.x || gap > LEDGE_GRAB_REACH {
            continue;
        }
        let rise = tile.max.y - feet;
        if rise <= 0.0 || rise > LEDGE_MAX_RISE {
            continue;
        }
        let target = Vec2::new(near_edge + facing * half_size.x, tile.max.y + half_size.y);
        if !rect_is_free(target, half_size, blocking) {
            continue;
        }
        if !rect_is_free(Vec2::new(pos.x, target.y), half_size, blocking) {
            continue;
        }
        if best.map_or(true, |b| target.y < b.y) {
            best = Some(target);
        }
    }
    best
}

// `tile`'ın hemen üstüne oturan merdiven karosu: aynı sütunda, alt kenarı `tile`'ın
// üst kenarına değen karo. Yoksa None.
pub fn ladder_tile_above(tile: Rect, ladders: &[Rect]) -> Option<Rect> {
    ladders.iter().copied().find(|other| {
        (other.center().x - tile.center().x).abs() < 0.5
            && (other.min.y - tile.max.y).abs() < 0.5
    })
}

pub fn find_ladder(pos: Vec2, half_size: Vec2, ladders: &[Rect]) -> Option<LadderContact> {
    // =========================================================================
    // 🎯 [GÖREV: Merdiven / Merdiven Arama - MUSTAFA'NIN SAHASI]
    // Sıra: 1/8 (merdiven görevlerinin ilki)
    // Girdi: pos (kutunun merkezi), half_size, ladders (bütün merdiven karoları)
    // Kural: Kutunun değdiği merdiven sütununu LadderContact olarak döndür.
    // 1. Aday karo iki şartı birden sağlar:
    //    a. Sütun: pos.x karonun içinde. Sol kenar dahil, sağ kenar hariç
    //       (tile.min.x <= pos.x < tile.max.x): yan yana iki sütunun sınırında tek aday çıkar.
    //    b. Çakışma: kutu karoyla çakışıyor, yani rect_is_free(pos, half_size, &[karo])
    //       false. Kenar kenara temas (merdivenin üstünde durmak) çakışma değildir.
    // 2. Aday yoksa None.
    // 3. Birden fazla aday varsa en üsttekinden (max.y'si en büyük olan) başla.
    // 4. Sütunun tepesine tırman: ladder_tile_above(karo, ladders) Some döndükçe
    //    o karoya geç. Arada boşluk varsa boşluğun altında kalırsın.
    // 5. Vardığın karodan sonucu kur: center_x = karonun merkez x'i, top = karonun max.y'si.
    // 6. Boyutu parametreden oku: PLAYER_HALF_SIZE sabitini kullanma.
    // Doğrulama: cargo test ladder_find
    // =========================================================================
    let mut best: Option<Rect> = None;
    for tile in ladders {
        if pos.x < tile.min.x || pos.x >= tile.max.x {
            continue;
        }
        if rect_is_free(pos, half_size, &[*tile]){
            continue;
        }
        if best.map_or(true, |b| tile.max.y > b.max.y) {
                best = Some(*tile);
        }
    }
    let mut tile = best?;
    while let Some(above) = ladder_tile_above(tile,ladders) { tile = above;}
    Some(LadderContact { center_x: tile.center().x, top: tile.max.y })
}

pub fn ladder_top_tiles(ladders: &[Rect]) -> Vec<Rect> {
    // =========================================================================
    // 🎯 [GÖREV: Merdiven / Tepe Karoları - MUSTAFA'NIN SAHASI]
    // Sıra: 2/8
    // Girdi: ladders (bütün merdiven karoları)
    // Kural: Üstüne basılabilen merdiven karolarını döndür.
    // 1. Tepe karosu: hemen üstünde başka merdiven karosu OLMAYAN karo
    //    (ladder_tile_above(karo, ladders) None).
    // 2. Her sütunun kendi tepesi vardır; ortasında boşluk olan sütunda boşluğun
    //    altındaki parçanın en üst karosu da tepedir.
    // 3. Karoları değiştirmeden döndür (aynı Rect). Liste boşsa boş Vec.
    // Doğrulama: cargo test ladder_top_tiles
    // =========================================================================
    ladders
    .iter()
    .copied()
    .filter(|tile| ladder_tile_above(*tile, ladders).is_none())
    .collect()
}

pub fn stand_up_position(
    pos: Vec2,
    roll_half: Vec2,
    stand_half: Vec2,
    blocking: &[Rect],
) -> Option<Vec2> {
    // =========================================================================
    // 🎯 [GÖREV: Yuvarlanma / Ayağa Kalkma Yeri - MUSTAFA'NIN SAHASI]
    // Girdi: pos (yuvarlanan oyuncunun merkezi), roll_half (şimdiki küçük kutu),
    //        stand_half (dönülecek ayaktaki kutu), blocking (engeller)
    // Kural: Oyuncu bu noktada ayağa kalkarsa merkezinin olacağı konumu döndür.
    // 1. Ayaklar yerinden oynamaz: ayak y'si = pos.y - roll_half.y.
    // 2. Ayaktaki merkez: x aynı, y = ayak y'si + stand_half.y.
    // 3. Ayaktaki kutu orada boşsa (rect_is_free(merkez, stand_half, blocking))
    //    Some(merkez), değilse None.
    // 4. Boyutları parametrelerden oku: PLAYER_HALF_SIZE / ROLL_HALF_SIZE sabitlerini kullanma.
    // =========================================================================
    let feet = pos.y - roll_half.y;
    let stand_pos = Vec2::new(pos.x, feet + stand_half.y);
    if rect_is_free(stand_pos, stand_half, blocking) {
        Some(stand_pos)
    } else {
        None
    }
}

pub fn jump_gravity(height: f32, time_to_apex: f32) -> f32 {
    // =========================================================================
    // 🎯 [GÖREV: Zıplama 3 Tile / Yerçekimi - MUSTAFA'NIN SAHASI]
    // Girdi: height (px), time_to_apex (sn)
    // Kural: Tepe noktasında dikey hız sıfırdır. Sabit ivmeyle `time_to_apex`
    // sürede tam `height` kadar yükselten yerçekimini (px/sn², pozitif) döndür.
    // =========================================================================
    2.0 * height / (time_to_apex * time_to_apex)
}

pub fn jump_velocity(height: f32, time_to_apex: f32) -> f32 {
    // =========================================================================
    // 🎯 [GÖREV: Zıplama 3 Tile / Kalkış Hızı - MUSTAFA'NIN SAHASI]
    // Girdi: height (px), time_to_apex (sn)
    // Kural: jump_gravity ile aynı yerçekimi altında, tepeye tam `time_to_apex`
    // sürede varan kalkış hızını (px/sn, pozitif) döndür.
    // =========================================================================
    2.0 * height / time_to_apex
}

#[derive(Component)]
pub struct Player {
    pub speed: f32,
    pub jump_power: f32,
    pub velocity: Vec2,
    pub is_grounded: bool,
    pub jump_buffer: f32,
    pub half_size: Vec2,
    // > 0 iken tek yönlü platformlar oyuncu için yok sayılır (platformdan inme).
    pub drop_through_timer: f32,
    // Basılı yön tuşu: -1 sol, 0 yok, +1 sağ. Duvara dayanınca sıfırlanan velocity.x'in aksine niyeti taşır.
    pub move_dir: f32,
    // Some iken oyuncu kenara tırmanıyor: yerçekimi ve çarpışma onu atlar.
    pub ledge_climb: Option<LedgeClimb>,
    // > 0 iken yeni tutunma başlamaz.
    pub ledge_lockout: f32,
    // Some iken oyuncu yuvarlanıyor: half_size küçülmüştür, yatay hızı roll yönetir.
    pub roll: Option<Roll>,
    // > 0 iken bekleyen bir yuvarlanma isteği var.
    pub roll_buffer: f32,
    // > 0 iken yeni yuvarlanma başlamaz.
    pub roll_cooldown: f32,
    // Son basılan yön: -1 sol, +1 sağ. Yön tuşu bırakılınca move_dir'in aksine sıfırlanmaz.
    pub facing: f32,
    // Basılı dikey tuş: +1 yukarı, 0 yok, -1 aşağı. move_dir'in dikey karşılığı.
    pub climb_dir: f32,
    // true iken oyuncu merdivende: yerçekimi yok, hızını player_ladder yazar.
    pub on_ladder: bool,
    // Platformdan iniş sürüyor: inişin başında açılır, yere basınca kapanır.
    pub todown: bool,
    // Some iken oyuncu bir zıplamanın yükseliş evresinde (değişken zıplama).
    pub jump: Option<Jump>,
}

impl Player {
    // Hasar gibi dış etkenler tırmanışı keser: oyuncu olduğu yerden düşer ve
    // kısa süre yeniden tutunamaz.
    pub fn interrupt_ledge_climb(&mut self) {
        if self.ledge_climb.take().is_some() {
            self.ledge_lockout = LEDGE_LOCKOUT_TIME;
            self.is_grounded = false;
        }
    }
}

impl Default for Player {
    fn default() -> Self {
        Self {
            speed: 96.0,
            jump_power: jump_velocity(JUMP_HEIGHT, JUMP_TIME_TO_APEX),
            velocity: Vec2::ZERO,
            is_grounded: false,
            jump_buffer: 0.0,
            drop_through_timer: 0.0,
            move_dir: 0.0,
            ledge_climb: None,
            ledge_lockout: 0.0,
            roll: None,
            roll_buffer: 0.0,
            roll_cooldown: 0.0,
            facing: 1.0,
            climb_dir: 0.0,
            on_ladder: false,
            todown: false,
            jump: None,
            half_size: PLAYER_HALF_SIZE,
        }
    }
}

#[derive(Default, Bundle)]
pub struct PlayerBundle {
    pub player: Player,
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        // init_player runs in Update, Added<Player> ensures it only fires once after spawning.
        app.add_systems(Update, (init_player, draw_player_debug, sync_player_body));
        // =========================================================================
        // 🎯 [GÖREV: Sistemleri Zincirleme (System Ordering) - MUSTAFA'NIN SAHASI]
        // Kural: player_input, player_gravity_and_jump ve player_physics_sweep
        // sistemlerini FixedUpdate içinde sırasıyla çalışacak şekilde (chain) ekle.
        // =========================================================================
        app.add_systems(
            FixedUpdate,
            (
                player_input,
                // =========================================================================
                // 🎯 [GÖREV: Merdiven / Zincire Ekleme - MUSTAFA'NIN SAHASI]
                // Sıra: 8/8 (EN SON)
                // Girdi: player_ladder sistemi, bu FixedUpdate zinciri
                // DİKKAT: Bu görevi EN SON yap. player_ladder'ın gövdesi (3/8), find_ladder
                // (1/8), ladder_top_tiles (2/8) ve dört koruma (4-7/8) bitmeden zincire
                // eklersen oyun ilk fizik adımında todo!() ile çöker.
                // Kural: player_ladder'ı tam bu satıra ekle.
                // 1. player_input'tan SONRA: climb_dir, jump_buffer ve drop_through_timer taze
                //    olmalı; merdivendeyken player_input'un yazdığı velocity.x'i ezebilmeli.
                // 2. player_roll'dan ÖNCE: aynı adımda hem tutunma hem roll istenirse merdiven
                //    kazanmalı (roll başlamadan on_ladder yazılmış olmalı).
                // 3. player_gravity_and_jump'tan ÖNCE: W / ArrowUp tutunurken zıplama isteği de
                //    yazar; zıplama çalışmadan önce tutunma o isteği silmeli.
                // Doğrulama: cargo test ladder_plugin
                // =========================================================================
                // =========================================================================
                // 🎯 [GÖREV: Yuvarlanma / Zincire Ekleme - MUSTAFA'NIN SAHASI]
                // Girdi: player_roll sistemi, bu FixedUpdate zinciri
                // Kural: player_roll'u tam bu satıra ekle.
                // 1. player_input'tan SONRA: roll_buffer ve move_dir taze olmalı, roll
                //    player_input'un yazdığı velocity.x'i ezebilmeli.
                // 2. player_gravity_and_jump'tan ÖNCE: aynı adımda basılan zıplamayı roll
                //    bastırmalı, player_physics_sweep oyuncuyu roll hızıyla taşımalı.
                // Doğrulama: cargo test roll_plugin
                // =========================================================================
                player_ladder,
                player_roll,
                player_gravity_and_jump,
                player_physics_sweep,
                player_ledge_climb,
            )
                .chain()
                .run_if(players_adopted_by_world),
        );
    }
}

// Oyuncu ilk karelerde hâlâ level yükleyicinin bir layer'ının çocuğu olabilir: Transform'u level-lokaldir
// ve duvarların GlobalTransform'u henüz yayılmamıştır. Fizik bu pencerede koşarsa
// oyuncu çarpışmasız düşer, sonra zeminin içine gömülü olarak dünyaya taşınır.
// Dünya entity'sine evlat edinilene kadar oyuncu sistemleri bekler.
fn players_adopted_by_world(
    players: Query<&ChildOf, With<Player>>,
    worlds: Query<(), With<MovementWorld>>,
) -> bool {
    players
        .iter()
        .all(|child_of| worlds.contains(child_of.parent()))
}

fn init_player(mut commands: Commands, mut query: Query<(Entity, &mut Transform), Added<Player>>) {
    for (entity, mut transform) in &mut query {
        transform.translation.y += 48.0;
        //commands.entity(entity).remove_parent_in_place();
        commands.entity(entity).with_children(|parent| {
            parent.spawn((
                PlayerBody,
                Sprite {
                    color: Color::srgb(0.2, 0.8, 0.2), // Yesil renk
                    custom_size: Some(PLAYER_BODY_SIZE),
                    ..default()
                },
                // Gövdenin tabanı çarpışma kutusunun tabanıyla hizalı.
                Transform::from_xyz(0.0, PLAYER_BODY_SIZE.y / 2.0 - PLAYER_HALF_SIZE.y, 0.0),
            ));
        });
    }
}

// Oyuncunun görünen gövdesi (çocuk sprite).
#[derive(Component)]
pub struct PlayerBody;

// Gövdenin, verilen çarpışma kutusuna oturan lokal Transform'u: kutu küçülünce
// gövde aynı oranda ölçeklenir, tabanı kutunun tabanıyla hizalı kalır.
pub fn player_body_transform(half_size: Vec2) -> Transform {
    let scale = half_size / PLAYER_HALF_SIZE;
    Transform::from_xyz(0.0, PLAYER_BODY_SIZE.y * scale.y / 2.0 - half_size.y, 0.0)
        .with_scale(scale.extend(1.0))
}

// Görsel senkron fizikten ayrı: kare başına bir kez, Update'te.
fn sync_player_body(
    players: Query<&Player>,
    mut bodies: Query<(&ChildOf, &mut Transform), With<PlayerBody>>,
) {
    for (child_of, mut transform) in &mut bodies {
        if let Ok(player) = players.get(child_of.parent()) {
            *transform = player_body_transform(player.half_size);
        }
    }
}

pub fn sweep_aabb<W, P, IW, IP>(
    pos: Vec2,
    velocity: Vec2,
    half_size: Vec2,
    dt: f32,
    get_walls: W,
    get_platforms: P,
) -> (Vec2, Vec2, bool)
where
    W: Fn() -> IW,
    P: Fn() -> IP,
    IW: Iterator<Item = Rect>,
    IP: Iterator<Item = Rect>,
{
    let delta = velocity * dt;
    let mut resolved_pos = pos;
    let mut resolved_vel = velocity;
    let mut is_grounded = false;

    // Resolve X
    if delta.x != 0.0 {
        let mut min_t = 1.0;
        let mut hit_normal_x = 0.0;

        let p_rect = Rect::from_center_half_size(Vec2::new(pos.x, pos.y), half_size);

        for w_rect in get_walls() {
            let expanded = Rect::from_center_half_size(
                w_rect.center(),
                w_rect.half_size() + half_size - Vec2::new(0.5, 0.5),
            );

            if delta.x > 0.0 && p_rect.max.x <= w_rect.min.x {
                let t = (w_rect.min.x - p_rect.max.x) / delta.x;
                if t >= 0.0
                    && t < min_t
                    && p_rect.center().y < expanded.max.y
                    && p_rect.center().y > expanded.min.y
                {
                    min_t = t;
                    hit_normal_x = -1.0;
                }
            } else if delta.x < 0.0 && p_rect.min.x >= w_rect.max.x {
                let t = (w_rect.max.x - p_rect.min.x) / delta.x;
                if t >= 0.0
                    && t < min_t
                    && p_rect.center().y < expanded.max.y
                    && p_rect.center().y > expanded.min.y
                {
                    min_t = t;
                    hit_normal_x = 1.0;
                }
            }
        }

        if min_t < 1.0 {
            resolved_pos.x += delta.x * min_t + hit_normal_x * 0.01;
            resolved_vel.x = 0.0;
        } else {
            resolved_pos.x += delta.x;
        }
    }

    // Resolve Y
    if delta.y != 0.0 {
        let mut min_t = 1.0;
        let mut hit_normal_y = 0.0;

        let p_rect = Rect::from_center_half_size(Vec2::new(resolved_pos.x, pos.y), half_size);

        for w_rect in get_walls() {
            let expanded = Rect::from_center_half_size(
                w_rect.center(),
                w_rect.half_size() + half_size - Vec2::new(0.5, 0.5),
            );

            if delta.y > 0.0 && p_rect.max.y <= w_rect.min.y {
                let t = (w_rect.min.y - p_rect.max.y) / delta.y;
                if t >= 0.0
                    && t < min_t
                    && p_rect.center().x < expanded.max.x
                    && p_rect.center().x > expanded.min.x
                {
                    min_t = t;
                    hit_normal_y = -1.0;
                }
            } else if delta.y < 0.0 && p_rect.min.y >= w_rect.max.y {
                let t = (w_rect.max.y - p_rect.min.y) / delta.y;
                if t >= 0.0
                    && t < min_t
                    && p_rect.center().x < expanded.max.x
                    && p_rect.center().x > expanded.min.x
                {
                    min_t = t;
                    hit_normal_y = 1.0;
                }
            }
        }

        if delta.y < 0.0 {
            for p_rect_wall in get_platforms() {
                let expanded = Rect::from_center_half_size(
                    p_rect_wall.center(),
                    p_rect_wall.half_size() + half_size - Vec2::new(0.1, 0.1),
                );

                if p_rect.min.y >= p_rect_wall.max.y {
                    let t = (p_rect_wall.max.y - p_rect.min.y) / delta.y;
                    if t >= 0.0
                        && t < min_t
                        && p_rect.center().x < expanded.max.x
                        && p_rect.center().x > expanded.min.x
                    {
                        min_t = t;
                        hit_normal_y = 1.0;
                    }
                }
            }
        }

        if min_t < 1.0 {
            resolved_pos.y += delta.y * min_t + hit_normal_y * 0.01;
            if hit_normal_y == 1.0 {
                is_grounded = true;
            }
            resolved_vel.y = 0.0;
        } else {
            resolved_pos.y += delta.y;
        }
    }

    (resolved_pos, resolved_vel, is_grounded)
}

pub fn resolve_overlaps(
    pos: Vec2,
    half_size: Vec2,
    walls: impl Iterator<Item = Rect>,
) -> (Vec2, bool) {
    // =========================================================================
    // 🎯 [GÖREV: Çarpışma Ayrıştırma (Depenetration / Push-Out) - MUSTAFA'NIN SAHASI]
    // Girdi: pos (Vec2), half_size (Vec2), walls (impl Iterator<Item = Rect>)
    // Kural:
    // 1. Oyuncu bir duvar kutusu ile çakışıyorsa (AABB overlap_x > 0.0 ve overlap_y > 0.0),
    //    minimum örtüşme ekseninde (en sığ yönde) duvarın dışına itilmelidir.
    // 2. Yukarı doğru itilirse (zemine basma) bool bayrağı `true` dönmelidir.
    // 3. Çakışma yoksa pos aynen dönmeli, bool `false` olmalıdır.
    // =========================================================================
    let mut current_pos = pos;
    let mut pushed_up = false;
    for wall in walls {
        let delta = current_pos - wall.center();
        let total_half = half_size + wall.half_size();
        let overlap_x = total_half.x - delta.x.abs();
        let overlap_y = total_half.y - delta.y.abs();
        if overlap_x > 0.0 && overlap_y > 0.0 {
            if overlap_y < overlap_x {
                if delta.y > 0.0 {
                    current_pos.y += overlap_y;
                    pushed_up = true;
                } else {
                    current_pos.y -= overlap_y;
                }
            } else {
                if delta.x > 0.0 {
                    current_pos.x += overlap_x;
                } else {
                    current_pos.x -= overlap_x;
                }
            }
        }
    }
    return (current_pos, pushed_up);
}

pub fn player_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut query: Query<(&mut Transform, &mut Player)>,
) {
    // =========================================================================
    // 🎯 [GÖREV: Input (Girdi) Sistemi - MUSTAFA'NIN SAHASI]
    // Kural: Klavyeyi oku (A/D, Sol/Sağ). Yalnızca player.velocity.x'i belirle
    // ve zıplama tuşuna basıldıysa jump_buffer'ı ayarla. Başka hiçbir şeye dokunma.
    // =========================================================================

    for (mut transform, mut player) in &mut query {
        //let pos_global = global_transform.translation().truncate();

        let mut direction = 0.0;
        if keyboard.pressed(KeyCode::ArrowLeft) || keyboard.pressed(KeyCode::KeyA) {
            direction -= 1.0;
        }
        if keyboard.pressed(KeyCode::ArrowRight) || keyboard.pressed(KeyCode::KeyD) {
            direction += 1.0;
        }

        player.velocity.x = direction * player.speed;
        player.move_dir = direction;
        if direction != 0.0 {
            player.facing = direction;
        }
        if keyboard.just_pressed(KeyCode::ShiftLeft) || keyboard.just_pressed(KeyCode::KeyL) {
            player.roll_buffer = ROLL_BUFFER_TIME;
        }
        // Dikey niyet (merdiven): yukarı W / ArrowUp, aşağı S / ArrowDown. İkisi birden 0.
        let mut climb = 0.0;
        if keyboard.pressed(KeyCode::ArrowUp) || keyboard.pressed(KeyCode::KeyW) {
            climb += 1.0;
        }
        if keyboard.pressed(KeyCode::ArrowDown) || keyboard.pressed(KeyCode::KeyS) {
            climb -= 1.0;
        }
        player.climb_dir = climb;

        // =========================================================================
        // 🎯 [GÖREV: Platformdan İnme / Girdi - MUSTAFA'NIN SAHASI]
        // Girdi: keyboard, player.jump_buffer, player.drop_through_timer
        // Kural: Aşağı tuşu (S ya da ArrowDown) basılıyken zıplama tuşuna
        // basılırsa zıplama YERİNE inme isteği yaz: drop_through_timer'ı
        // DROP_THROUGH_TIME yap, jump_buffer'a dokunma. Aşağı tuşu basılı
        // değilse eski davranış: jump_buffer = 0.15.
        // =========================================================================
        let down_held = keyboard.pressed(KeyCode::KeyS) || keyboard.pressed(KeyCode::ArrowDown);
        let jump_held = keyboard.any_pressed(JUMP_KEYS);
        if keyboard.just_pressed(KeyCode::Space)
            || keyboard.just_pressed(KeyCode::ArrowUp)
            || keyboard.just_pressed(KeyCode::KeyW)
        {
            if down_held {
                player.drop_through_timer = DROP_THROUGH_TIME;
            } else {
                player.jump_buffer = 0.15;
            }
        }

        if let Some(jump) =  &mut player.jump{
            if !jump_held{
                jump.released = true;
            }
        }
        // =========================================================================
        // 🎯 [GÖREV: Değişken Zıplama / Bırakma - MUSTAFA'NIN SAHASI]
        // Sıra: 2/3 (önce 1/3: durum açılmadan işlenecek bir şey yoktur)
        // Girdi: keyboard, JUMP_KEYS, player.jump
        // Oyunda görünen: yükselirken tuşu bırakmak hiçbir şeyi değiştirmiyor.
        // Kural: Zıplama durumu açıkken tuş bırakılmışsa durumun "bırakıldı" işaretini aç.
        // 1. "Basılı": JUMP_KEYS'ten herhangi biri basılı. Biri bırakılıp öbürü tutuluyorsa
        //    bırakılmış sayılmaz.
        // 2. İşaret burada yalnız açılır, hiç kapatılmaz: havada yeniden basmak artmış
        //    yerçekimini geri almaz.
        // 3. Durum yoksa hiçbir şey yapma: durumu bu sistem açmaz.
        // 4. "Bu karede bırakıldı" olayına değil, tuşun şu anki hâline bak. Olay tek karede
        //    görünür: fizik adımı düşmeyen karede ya da kalkıştan önce bırakılan tuş kaybolur.
        // Doğrulama: cargo test test_variable_jump_  (bu adımdan sonra 3 yeni test hâlâ
        //    kırmızı kalır: merdiven, 3/3'ün işi)
        // =========================================================================

        // GLOBAL COORDINATE PHYSICS
    }
}

pub fn player_gravity_and_jump(
    time: Res<Time<Fixed>>, // BİLGİ HAPI: Res<Time> değil, Fixed zaman kancası!
    mut query: Query<&mut Player>,
) {
    // =========================================================================
    // 🎯 [GÖREV: Yerçekimi ve Zıplama Sistemi - MUSTAFA'NIN SAHASI]
    // Kural: Player'ın y eksenindeki hızını (velocity.y) gravity ve jump_buffer
    // kurallarına göre güncelle. dt olarak time.delta_secs() kullan.
    // =========================================================================
    let dt = time.delta_secs();
    let gravity = jump_gravity(JUMP_HEIGHT, JUMP_TIME_TO_APEX);
    for mut player in &mut query {
        if player.drop_through_timer > 0.0 {
            player.drop_through_timer -= dt;
        }
        if player.jump_buffer > 0.0 {
            player.jump_buffer -= dt;
        }
        
        // =========================================================================
        // 🎯 [GÖREV: Tırmanışta ve Merdivende Sayaçlar - MUSTAFA'NIN SAHASI]
        // Girdi: player.ledge_climb, player.on_ladder, player.jump_buffer,
        //        player.drop_through_timer, dt
        // Sorun: Bu döngüdeki iki erken çıkış (kenara tırmanış ve merdiven) döngünün kalanını
        //    atlıyor; atlanan kısımda iki sayacın zamanla azaltılması da var. player_input ise
        //    sayaçları her durumda kuruyor. Oyunda: 0,3 sn'lik tırmanışın başında basılan zıplama
        //    tampon süresinde sönmüyor, tırmanış bitince oyuncuyu zıplatıyor. Tırmanışta
        //    S + Space ise tırmanış bitince oyuncuyu çıktığı platformdan hemen aşağı indiriyor.
        // Kural: Oyuncu kenara tırmanırken ve merdivendeyken de jump_buffer ve drop_through_timer
        //    zamanla azalmalı. Tampon süresi içinde biten bir tırmanışın sonunda hâlâ canlı olan
        //    istek tırmanış bitince uygulanır (zıplama ya da inme); süresi geçmiş olan sönmüştür.
        //    Yerçekimi ve zıplama bu iki durumda yine işlemez: konumu ve hızı player_ledge_climb
        //    ile player_ladder yönetir. Sayaçlar normal yoldaki gibi yalnız pozitifken azalır;
        //    sıfır olan (silinmiş) istek sıfır kalır (merdiven testleri bunun tam sıfır olduğuna bakar).
        // Doğrulama: cargo test test_frozen_timers_, sonra tam paket: cargo test
        // =========================================================================
        if player.ledge_climb.is_some() {
            player.jump = None;
            continue; // tırmanırken konumu player_ledge_climb yönetir
        }
        // =========================================================================
        // 🎯 [GÖREV: Merdiven / Koruma: Yerçekimi - MUSTAFA'NIN SAHASI]
        // Sıra: 4/8
        // Girdi: player.on_ladder
        // Kural: Oyuncu merdivendeyken bu sistem ona hiç dokunmamalı: yerçekimi yok,
        // zıplama yok. Tek istisna sayaçlar (jump_buffer, drop_through_timer): onlar
        // merdivendeyken de azalır. Döngünün kalanını bu oyuncu
        // için atla. Merdivendeki oyuncunun hızını ve zıplama isteğini player_ladder
        // yönetir.
        // Doğrulama: cargo test ladder_guard_gravity (sayaçlar: test_frozen_timers_ladder_)
        // =========================================================================
        if player.on_ladder { continue;} // merdivende hızı player_ladder yönetir.
        // =========================================================================
        // 🎯 [GÖREV: Platformdan İnme / Sayaç - MUSTAFA'NIN SAHASI]
        // Girdi: player.drop_through_timer, player.is_grounded, dt
        // Kural: Sayaç pozitifse dt kadar azalt. Sayaç hâlâ pozitifse oyuncuyu
        // yerden kes (is_grounded = false) ki aşağıdaki yerçekimi devreye girsin.
        // =========================================================================
        if player.roll.is_some() {
            player.drop_through_timer = 0.0; // yuvarlanırken platformdan inilmez
        }
        if player.drop_through_timer > 0.0 && player.is_grounded {
            player.is_grounded = false;
            player.todown = true;
        }
        // =========================================================================
        // 🎯 [GÖREV: Değişken Zıplama / Durum ve Yerçekimi - MUSTAFA'NIN SAHASI]
        // Sıra: 1/3
        // Girdi: player.jump, player.velocity.y, player.is_grounded, player.ledge_climb,
        //        gravity, dt, JUMP_CUT_GRAVITY (dosyanın başında)
        // Oyunda görünen: tuşa kısa da uzun da bassan aynı zıplama (3,11 karo).
        // Kural:
        // 1. Açılış: yerden kalkış anında yeni bir durum başlar, "bırakıldı" kapalı. Önceden
        //    kalmış bir durum olsa bile yenisi temiz başlar.
        // 2. Seçim: durum açık, "bırakıldı" açık ve oyuncu yükseliyorsa yerçekimi
        //    JUMP_CUT_GRAVITY katıdır. Hıza doğrudan dokunulmaz: yükselme birden kesilmez.
        // 3. Tepe: yükseliş bittiyse (dikey hız sıfır ya da aşağı; tavana çarpan da) durum
        //    kapanır ve düşüş bugünkü yerçekimiyle olur.
        // 4. Yere iniş ve kenara tırmanma da durumu kapatır. Nereye yazacağın senin seçimin.
        //    Yukarıdaki erken çıkışlara dikkat: atlanan satır o adımda çalışmaz.
        //    (Merdiven 3/3'te.)
        // Doğrulama: cargo test test_variable_jump_  (bu adımdan sonra 12 yeni test hâlâ
        //    kırmızı kalır: onlar 2/3 ve 3/3'ün işi)
        // =========================================================================
        
        // Yuvarlanırken zıplama başlamaz; istek bekler, süresi dolmadan ayağa kalkılırsa çalışır.
        if player.is_grounded && player.jump_buffer > 0.0 && player.roll.is_none() {
            player.jump = Some(Jump { released:false});
            player.velocity.y = player.jump_power;
            player.is_grounded = false;
            player.jump_buffer = 0.0;
        }

        if player.velocity.y <= 0.0{
            player.jump = None
        }
        if !player.is_grounded {
            if let Some(jump) = &player.jump {
                if jump.released{
                    player.velocity.y -= gravity *JUMP_CUT_GRAVITY * dt;
                } else {
                    player.velocity.y -= gravity * dt;
                }
            } else {
                player.velocity.y -= gravity * dt;
            }
            
        }
        
        
        if player.is_grounded{
            player.jump = None;
        }
        
    }
}

pub fn player_physics_sweep(
    time: Res<Time<Fixed>>,
    mut query: Query<(&mut Transform, &mut Player)>,
    wall_query: Query<(&GlobalTransform, &crate::colliders::Wall), Without<Player>>,
    platform_query: Query<(&GlobalTransform, &crate::colliders::Platform), Without<Player>>,
    ladder_query: Query<&GlobalTransform, (With<crate::colliders::Ladder>, Without<Player>)>,
    mut local_printed: Local<bool>,
) {
    // =========================================================================
    // 🎯 [GÖREV: Tek Koordinat Uzayı (Single Source of Truth) - MUSTAFA'NIN SAHASI]
    // Girdi: Query<(&mut Transform, &mut Player)> + duvar/platform sorguları
    // Kural:
    // 1. Oyuncu artık #[worldly]: lokal Transform'u = dünya konumu. Oyuncunun
    //    konumunu GlobalTransform'dan OKUMA (PostUpdate'e kadar bayattır).
    //    Konumu `transform.translation.truncate()` ile oku.
    // 2. Sonucu delta olarak EKLEME; çözülmüş konumu Transform'a MUTLAK olarak yaz.
    // 3. Oyuncu sorgusundan &GlobalTransform'u tamamen çıkar.
    //    (Duvar/platform tarafı GlobalTransform okumaya devam eder: onlar statik.)
    // Doğrulama: cargo test physics_
    // =========================================================================
    let get_walls = || {
        wall_query
            .iter()
            .map(|(global_transform, _)| {
                let tile_x = global_transform.translation().x;
                let tile_y = global_transform.translation().y;
                Rect::from_center_size(Vec2::new(tile_x, tile_y), Vec2::new(16.0, 16.0))
            })
    };

    let get_platforms = || {
        platform_query.iter().map(|(global_transform, _)| {
            let tile_x = global_transform.translation().x;
            let tile_y = global_transform.translation().y;
            Rect::from_center_size(Vec2::new(tile_x, tile_y), Vec2::new(16.0, 16.0))
        })
    };

    // Bütün merdiven karoları. Tepe karoları tırmanmayan oyuncu için tek yönlü platformdur.
    let ladders: Vec<Rect> = ladder_query
        .iter()
        .map(|gt| Rect::from_center_size(gt.translation().truncate(), Vec2::splat(TILE)))
        .collect();
    let ladders_tops = ladder_top_tiles(&ladders);
    let dt = time.delta_secs();
    for (mut transform, mut player) in &mut query {
        if player.ledge_climb.is_some() {
            continue; // tırmanırken konumu player_ledge_climb yönetir
        }
        let half_size = player.half_size;
        let pos_global = transform.translation.truncate();
        // =========================================================================
        // 🎯 [GÖREV: Platformdan İnme / Platform Filtresi - MUSTAFA'NIN SAHASI]
        // Girdi: player.drop_through_timer, get_platforms
        // Kural: Sayaç pozitifken bu oyuncu için hiçbir platform görünmemeli.
        // Hem aşağıdaki sweep_aabb çağrısı hem de en alttaki platform zemin
        // kontrolü (for p in get_platforms()) filtrelenmiş kaynağı kullanmalı.
        // Duvarlara (get_walls) dokunma.
        // =========================================================================
        // =========================================================================
        // 🎯 [GÖREV: Merdiven / Koruma: Platform Filtresi - MUSTAFA'NIN SAHASI]
        // Sıra: 5/8 (önce 2/8: ladder_top_tiles)
        // Girdi: ladders (yukarıda toplandı), ladder_top_tiles, player.on_ladder,
        //        get_active_platforms
        // Kural: get_active_platforms kaynağını genişlet ve daralt.
        // 1. Merdiven tepeleri de platformdur: ladder_top_tiles(&ladders) sonucunu
        //    (döngüden önce bir kez hesapla) get_platforms()'un ardına zincirle.
        //    Tırmanmayan oyuncu merdivenin tepesinde durabilmeli.
        // 2. Oyuncu merdivendeyken (on_ladder) hiçbir platform ve hiçbir tepe
        //    görünmemeli: merdiven platform sıralarının içinden geçer.
        // 3. İnme sayacı (dropping) tepeleri de gizlemeli: filtre, zincirlenmiş
        //    kaynağın tamamına uygulanır.
        // Duvarlara (get_walls) dokunma: merdivendeyken duvar çarpışması açık kalır.
        // Doğrulama: cargo test ladder_guard_platform
        // =========================================================================
        let dropping = player.drop_through_timer > 0.0;
        let climbing = player.on_ladder;
        let get_active_platforms = || {get_platforms()
        .chain(ladders_tops.iter().copied())
        .filter(move |_| !dropping && !climbing)};
        let (new_pos_global, new_vel, mut is_grounded) = sweep_aabb(
            pos_global,
            player.velocity,
            half_size,
            dt,
            &get_walls,
            &get_active_platforms,
        );

        let (new_pos_global, pushed_up) = resolve_overlaps(new_pos_global, half_size, get_walls());
        if pushed_up {
            is_grounded = true;
        }

        if !is_grounded && new_vel.y == 0.0 {
            let p_rect = Rect::from_center_half_size(new_pos_global, half_size);
            for w in get_walls() {
                if (p_rect.min.y - w.max.y).abs() < 0.1
                    && p_rect.max.x > w.min.x
                    && p_rect.min.x < w.max.x
                {
                    is_grounded = true;
                    break;
                }
            }
            if !is_grounded {
                for p in get_active_platforms() {
                    if (p_rect.min.y - p.max.y).abs() < 0.1
                        && p_rect.max.x > p.min.x
                        && p_rect.min.x < p.max.x
                    {
                        is_grounded = true;
                        break;
                    }
                }
            }
        }

        player.is_grounded = is_grounded;
        if player.is_grounded {
            player.todown = false;
        }
        player.velocity = new_vel;

        // Fark (delta) bul ve lokal transform'a ekle
        transform.translation.x = new_pos_global.x;
        transform.translation.y = new_pos_global.y;

        if !*local_printed {
            println!(
                "Player Global at: {:?} (Grounded: {}), Wall Count: {}, Platform Count: {}",
                new_pos_global,
                is_grounded,
                wall_query.iter().count(),
                platform_query.iter().count()
            );
            *local_printed = true;
        }
    }
}

pub fn player_ledge_climb(
    time: Res<Time<Fixed>>,
    mut query: Query<(&mut Transform, &mut Player)>,
    wall_query: Query<&GlobalTransform, (With<crate::colliders::Wall>, Without<Player>)>,
    platform_query: Query<&GlobalTransform, (With<crate::colliders::Platform>, Without<Player>)>,
) {
    let tile_rect = |gt: &GlobalTransform| {
        Rect::from_center_size(gt.translation().truncate(), Vec2::splat(TILE))
    };
    // Engel: duvarlar. Tutunulabilen: duvarlar + platformlar.
    let walls: Vec<Rect> = wall_query.iter().map(tile_rect).collect();
    let blocking = walls.clone();
    let mut grabbable = walls;
    grabbable.extend(platform_query.iter().map(tile_rect));

    let dt = time.delta_secs();
    for (mut transform, mut player) in &mut query {
        // =========================================================================
        // 🎯 [GÖREV: Kenara Tutunma / Durum Makinesi - MUSTAFA'NIN SAHASI]
        // Girdi: transform, player, dt, grabbable, blocking
        // Kural:
        // A. Kilit sayacı: ledge_lockout pozitifse dt kadar azalt.
        // B. Tırmanıyorsa (ledge_climb Some): elapsed'i dt kadar ilerlet, hızı sıfırla.
        //    - Bittiyse (is_finished): konumu `to` yap, is_grounded = true, ledge_climb None kalsın.
        //    - Bitmediyse: konumu climb.position() yap, ledge_climb'i geri yaz.
        //    Sonra bu oyuncu için döngünün kalanını atla.
        // C. Tırmanmıyorsa şu durumlarda hiçbir şey yapma: yerdeyse, yükseliyorsa
        //    (velocity.y > 0), yön tuşu basılı değilse (move_dir == 0), kilit sürüyorsa.
        // D. Aksi hâlde find_ledge_target'ı move_dir yönüyle çağır. Hedef varsa
        //    ledge_climb'i başlat (from = şimdiki konum, to = hedef, elapsed = 0) ve hızı sıfırla.
        // =========================================================================
        if player.ledge_lockout > 0.0 {
            player.ledge_lockout -= dt;
        }
        if let Some(mut climb) = player.ledge_climb.take() {
            climb.elapsed += dt;
            player.velocity = Vec2::ZERO;
            if climb.is_finished() {
                transform.translation.x = climb.to.x;
                transform.translation.y = climb.to.y;
                player.is_grounded = true;
            } else {
                let p = climb.position();
                transform.translation.x = p.x;
                transform.translation.y = p.y;
                player.ledge_climb = Some(climb);
            }
            continue;
        }
        // =========================================================================
        // 🎯 [GÖREV: Merdiven / Koruma: Kenara Tutunma - MUSTAFA'NIN SAHASI]
        // Sıra: 6/8
        // Girdi: player.on_ladder
        // Kural: Merdivendeki oyuncu havadadır ve yön tuşuna basabilir; yanındaki duvarın
        // kenarına tutunmamalı. Aşağıdaki roll şartını genişlet: yuvarlanırken YA DA
        // merdivendeyken yeni tutunma başlamaz.
        // Doğrulama: cargo test ladder_guard_ledge
        // =========================================================================
        // =========================================================================
        // 🎯 [GÖREV: Platformdan İnme / Koruma: Kenara Tutunma - MUSTAFA'NIN SAHASI]
        // Girdi: player.drop_through_timer, tutunmayı engelleyen mevcut şartlar (aşağıdaki if)
        // Sorun: Koşarken (A ya da D basılı) S + Space ile platformdan inilemiyor. Oyuncu ilk
        //    adımda düşmeye başlar; artık havadadır, ayakları platformun üst yüzünün biraz
        //    altındadır ve önündeki platform karosu bu fonksiyonun aradığı "kenar"dır. Tutunma
        //    başlar, oyuncu 0,3 sn sonra aynı platformun üstüne geri konar. Yön tuşu yokken sorun
        //    görünmez (hareket yönü sıfırsa tutunma aramaz).
        // Kural: İnme isteği verilmiş oyuncu, düşüp kenarın erişiminden çıkana kadar yeni bir
        //    kenara tutunmamalı. Süren tırmanışa ve başka oyunculara dokunma. Yön tuşu basılı ama
        //    inme isteği yokken tutunma eskisi gibi çalışır. Bir süre sonra tutunma yeniden mümkün.
        // Doğrulama: cargo test test_drop_ledge_
        // =========================================================================
        if player.roll.is_some() || player.on_ladder || player.todown { // yuvarlanırken ve merdşvendeyken yeni tutunma başlamaz.
            continue; // yuvarlanırken yeni tutunma başlamaz
        }
        if player.velocity.y > 0.0
            || player.move_dir == 0.0
            || player.ledge_lockout > 0.0
            || player.is_grounded
        {
            continue;
        }
        let pos = transform.translation.truncate();
        if let Some(target) = find_ledge_target(
            pos,
            player.half_size,
            player.move_dir,
            &grabbable,
            &blocking,
        ) {
            player.ledge_climb = Some(LedgeClimb {
                from: pos,
                to: target,
                elapsed: 0.0,
            });
        }
    }
}

pub fn player_roll(
    time: Res<Time<Fixed>>,
    mut query: Query<(&mut Transform, &mut Player)>,
    wall_query: Query<&GlobalTransform, (With<crate::colliders::Wall>, Without<Player>)>,
) {
    // Engel: duvarlar. Platformlar tek yönlüdür, ayağa kalkmayı engellemez.
    let blocking: Vec<Rect> = wall_query
        .iter()
        .map(|gt| Rect::from_center_size(gt.translation().truncate(), Vec2::splat(TILE)))
        .collect();

    let dt = time.delta_secs();
    for (mut transform, mut player) in &mut query {
        // =========================================================================
        // 🎯 [GÖREV: Yuvarlanma / Durum Makinesi - MUSTAFA'NIN SAHASI]
        // Girdi: transform, player, dt, blocking
        // Kural:
        // A. Sayaçlar: roll_cooldown pozitifse dt kadar azalt. roll_buffer pozitifse dt kadar azalt.
        // B. Yuvarlanıyorsa: roll'u player.roll.take() ile al (player.roll artık None),
        //    elapsed'i dt kadar ilerlet. Süre doldu mu? (elapsed >= ROLL_TIME)
        //    Ayağa kalkılacak yer: süre dolduysa stand_up_position'ı şimdiki konum, şimdiki
        //    half_size ve roll.stand_half_size ile çağır; dolmadıysa None.
        //    - Yer varsa (Some) ayağa kalk: transform.translation.y = dönen y,
        //      half_size = roll.stand_half_size, roll_cooldown = ROLL_COOLDOWN.
        //      roll'u geri yazma: player.roll None kalsın.
        //    - Yer yoksa (None) yuvarlanmaya devam: süre dolduysa ve yön tuşu basılıysa
        //      (move_dir != 0) roll.dir = move_dir. (Alçak tavanda uzayan roll yönlendirilir
        //      ki çıkmaz tünelden geri dönülebilsin; süre dolmadan yön kilitlidir.)
        //      Sonra velocity.x = roll.dir * ROLL_SPEED yaz (player_input her adım
        //      velocity.x'i ezer: her adım yazılmalı) ve roll'u player.roll'a geri yaz.
        //    Her iki durumda da bu oyuncu için döngünün kalanını atla (continue).
        // C. Yuvarlanmıyorsa şu durumlarda hiçbir şey yapma: yerde değilse, kenara
        //    tırmanıyorsa, roll_cooldown sürüyorsa, bekleyen istek yoksa (roll_buffer <= 0).
        // D. Aksi hâlde başlat: yön = move_dir (0 ise facing). roll = Some(Roll { yön,
        //    elapsed 0, stand_half_size = şimdiki half_size }). half_size = ROLL_HALF_SIZE.
        //    Ayaklar yerinde kalsın diye merkezi yükseklik farkı kadar
        //    (eski half_size.y - ROLL_HALF_SIZE.y) AŞAĞI indir. roll_buffer = 0.
        //    velocity.x = yön * ROLL_SPEED. x konumuna dokunma: oyuncuyu player_physics_sweep taşır.
        // =========================================================================

        if player.roll_cooldown > 0.0 {
            player.roll_cooldown -= dt;
        }
        if player.roll_buffer > 0.0 {
            player.roll_buffer -= dt;
        }
        if let Some(mut roll) = player.roll.take() {
            roll.elapsed += dt;
            let time_up = roll.elapsed >= ROLL_TIME;
            // =========================================================================
            // 🎯 [GÖREV: Roll'u Bozma / İptal Şartı - MUSTAFA'NIN SAHASI]
            // Girdi: player.move_dir, roll.dir, player.is_grounded, player.jump_buffer, time_up
            // Kural: Oyuncu roll'u iki komutla bozabilir; komut aynı adımda işlenir.
            // 1. Ters yön: basılı yön tuşu roll yönünün TERSİ ise (tuş yoksa ya da aynı
            //    yöndeyse değil).
            // 2. Zıplama: oyuncu yerdeyken bekleyen zıplama isteği varsa (jump_buffer > 0).
            //    Havada zıplanamaz, o yüzden havadaki istek roll'u bozmaz.
            // 3. İkisinden biri varsa, süre dolmamış olsa bile aşağıda ayağa kalkılacak yer
            //    aranmalı. Yer yoksa (alçak tavan) hiçbir şey değişmez: roll eskisi gibi sürer.
            // Ayağa kalkma kodu aynen kalır; yalnız `stand`'in hesaplandığı şart genişler.
            // Doğrulama: cargo test roll_cancel
            // =========================================================================
            let wants_reverse = player.move_dir * roll.dir < 0.0;
            let wants_jump = player.jump_buffer > 0.0 && player.is_grounded;
            let cancel = wants_jump || wants_reverse;
            let stand = if time_up || cancel{
                stand_up_position(
                    transform.translation.truncate(),
                    player.half_size,
                    roll.stand_half_size,
                    &blocking,
                )
            } else {
                None
            };
            if let Some(stand_pos) = stand {
                transform.translation.y = stand_pos.y;
                player.half_size = roll.stand_half_size;
                player.roll_cooldown = ROLL_COOLDOWN;
            } else {
                if time_up && player.move_dir != 0.0 {
                    roll.dir = player.move_dir;
                }
                player.velocity.x = roll.dir * ROLL_SPEED;
                player.roll = Some(roll);
            }
            continue;
        }
        // =========================================================================
        // 🎯 [GÖREV: Merdiven / Koruma: Roll - MUSTAFA'NIN SAHASI]
        // Sıra: 7/8
        // Girdi: player.on_ladder
        // Kural: Merdivendeyken roll başlamaz. Merdivenin dibinde ayakları yere değen
        // oyuncu is_grounded olabilir, o yüzden is_grounded şartı tek başına yetmez:
        // aşağıdaki "hiçbir şey yapma" şartına on_ladder'ı ekle. Bekleyen istek
        // (roll_buffer) silinmez, kendi süresinde söner.
        // Doğrulama: cargo test ladder_guard_roll
        // =========================================================================
        if !player.is_grounded || player.ledge_climb.is_some() || player.roll_cooldown > 0.0 || player.roll_buffer <= 0.0 || player.on_ladder{
            continue;
        }
        let dir = if player.move_dir != 0.0 {player.move_dir} else { player.facing};
        let stand_half_size = player.half_size;
        player.roll = Some(Roll {dir: dir , elapsed: 0.0, stand_half_size});
        player.half_size = ROLL_HALF_SIZE;
        transform.translation.y -= stand_half_size.y - ROLL_HALF_SIZE.y;
        player.roll_buffer = 0.0;
        // =========================================================================
        // 🎯 [GÖREV: Roll'u Bozma / Başlangıçta Zıplama İsteği - MUSTAFA'NIN SAHASI]
        // Girdi: player.jump_buffer
        // Kural: Roll ile aynı adımda basılan zıplama isteği burada silinmeli. Silinmezse
        // istek bir sonraki adımda hâlâ canlıdır ve yeni başlayan roll'u hemen bozar.
        // Doğrulama: cargo test roll_start_clears
        // =========================================================================
        player.jump_buffer = 0.0;
        player.velocity.x = dir * ROLL_SPEED;
    }
}

pub fn player_ladder(
    time: Res<Time<Fixed>>,
    mut query: Query<(&mut Transform, &mut Player)>,
    ladder_query: Query<&GlobalTransform, (With<crate::colliders::Ladder>, Without<Player>)>,
    wall_query: Query<&GlobalTransform, (With<crate::colliders::Wall>, Without<Player>)>,
) {
    let tile_rect = |gt: &GlobalTransform| {
        Rect::from_center_size(gt.translation().truncate(), Vec2::splat(TILE))
    };
    let ladders: Vec<Rect> = ladder_query.iter().map(tile_rect).collect();
    // Engel: duvarlar. Platformlar merdivendeki oyuncuyu engellemez.
    let blocking: Vec<Rect> = wall_query.iter().map(tile_rect).collect();

    let dt = time.delta_secs();
    for (mut transform, mut player) in &mut query {
        // =========================================================================
        // 🎯 [GÖREV: Merdiven / Durum Makinesi - MUSTAFA'NIN SAHASI]
        // Sıra: 3/8 (önce 1/8: find_ladder)
        // Girdi: transform, player, dt, ladders, blocking
        // Ön hazırlık: pos = şimdiki konum, half_size = player.half_size,
        //    ayak = pos.y - half_size.y.
        // Kural:
        // A. Merdivende DEĞİLSE (on_ladder false): tutunmayı dene, sonra her durumda
        //    bu oyuncu için döngünün kalanını atla (continue).
        //    A1. Şu durumlarda tutunma yok: yuvarlanıyorsa, kenara tırmanıyorsa, inme
        //        isteği sürüyorsa (drop_through_timer > 0).
        //    A2. Yukarı tutunma: climb_dir > 0 ve find_ladder(pos, half_size, &ladders) Some.
        //        (Aşağı tuşu havada ya da merdivenin dibinde TUTUNDURMAZ.)
        //    A3. Aşağı tutunma (merdivenin üstünden inme): climb_dir < 0, oyuncu yerde ve
        //        - ayakların altındaki şeritte merdiven var: find_ladder(şerit merkezi,
        //          şerit yarı boyutu, &ladders) Some. Şerit merkezi
        //          (pos.x, ayak - LADDER_FOOT_REACH / 2), yarı boyutu
        //          (half_size.x, LADDER_FOOT_REACH / 2).
        //        - oyuncu aşağı sığıyor: rect_is_free(pos - Vec2::Y * LADDER_FOOT_REACH,
        //          half_size, &blocking).
        //    A4. A2 ya da A3 tutuyorsa tutun: on_ladder = true, is_grounded = false,
        //        jump_buffer = 0 (W / ArrowUp zıplama isteği de yazmıştı),
        //        velocity = (0, climb_dir * LADDER_CLIMB_SPEED). Konuma dokunma.
        // B. Merdivendeyse beş bırakma şartına (B1, B2, B4, B5, B6) sırayla bak; ilk tutan
        //    şart merdiveni bıraktırır (on_ladder = false) ve döngünün kalanını atlatır.
        //    Bırakırken velocity.x'e DOKUNMA (player_input yazdı: oyuncu yürüyerek
        //    ayrılabilsin).
        //    B1. Bırakma: drop_through_timer > 0 (aşağı + zıplama) -> velocity.y = 0.
        //    B2. Atlama: jump_buffer > 0 ve yukarı basılı değil (climb_dir <= 0) ->
        //        velocity.y = jump_power, jump_buffer = 0, is_grounded = false.
        //    Ara not (B3, bırakma şartı DEĞİL): B1 ve B2 tutmadıysa, B4'e geçmeden önce
        //        her adım jump_buffer = 0 yaz. Yukarı basılıyken gelen zıplama isteği
        //        merdivende yutulur; oyuncu merdivende kalır.
        //    B4. Merdiven bitti: find_ladder(pos, half_size, &ladders) None -> velocity.y = 0.
        //        Some ise sonucu `contact` adıyla sakla: B6 ve C2 onu kullanır.
        //    B5. Zemine varış: climb_dir < 0 ve is_grounded -> velocity.y = 0
        //        (is_grounded true kalır).
        //    B6. Tepeye varış: climb_dir > 0 ve
        //        ayak + LADDER_CLIMB_SPEED * dt >= contact.top - CONTACT_SKIN ->
        //        transform.translation.y = contact.top + half_size.y, velocity.y = 0,
        //        is_grounded = true. (CONTACT_SKIN payı: ayaklar tepeye bu kadar
        //        yaklaşınca find_ladder teması kaybeder; oraya adım atılmadan tepeye çıkılır.)
        // C. Hiçbiri tutmadıysa tırman:
        //    C1. velocity = (0, climb_dir * LADDER_CLIMB_SPEED). climb_dir 0 ise oyuncu
        //        asılı kalır. Konumu sen taşıma: oyuncuyu player_physics_sweep taşır,
        //        duvar çarpışması açık kalır.
        //    C2. Sütuna hizala: kutu (contact.center_x, pos.y) noktasında boşsa
        //        (rect_is_free(.., half_size, &blocking)) transform.translation.x =
        //        contact.center_x. Boş değilse x'e dokunma.
        // Seviye kuralı: duvar çarpışması merdivende açık kaldığı için haritada merdiven
        //    karosunun hemen solunda ve sağında Wall olmamalı (cargo test ladder_level).
        // Doğrulama: cargo test ladder_state
        // =========================================================================
        let pos = transform.translation.truncate();
        let half_size = player.half_size;
        let feet = pos.y - half_size.y;
        if !player.on_ladder {
            if player.roll.is_some() || player.ledge_climb.is_some() || player.drop_through_timer > 0.0 {
                continue;
            }
            let grap_up = player.climb_dir > 0.0 && find_ladder(pos, half_size, &ladders).is_some();
            let strip_center = Vec2::new(pos.x, feet- LADDER_FOOT_REACH / 2.0);
            let strip_half = Vec2::new(half_size.x,LADDER_FOOT_REACH/2.0);
            let grap_down = player.climb_dir < 0.0 && player.is_grounded && find_ladder(strip_center, strip_half, &ladders).is_some() && rect_is_free(pos- Vec2::Y * LADDER_FOOT_REACH, half_size, &blocking);
            // =========================================================================
            // 🎯 [GÖREV: Değişken Zıplama / Merdiven - MUSTAFA'NIN SAHASI]
            // Sıra: 3/3
            // Girdi: player.jump; aşağıdaki iki yer: tutunma (hemen altta) ve merdivenden
            //        atlama (jump_power'ın yazıldığı dal)
            // Oyunda görünen: merdivenden atlayış, tuşa kısa da bassan hep tam yükseklikte.
            // Kural:
            // 1. Merdivenden atlama da yerden kalkış gibi yeni bir zıplama başlatır
            //    ("bırakıldı" kapalı).
            // 2. Merdivene tutunmak süren zıplamayı bitirir: durum kapanır.
            // Doğrulama: cargo test test_variable_jump_, sonra tam paket: cargo test
            // =========================================================================
            if grap_up || grap_down {
                player.on_ladder = true;
                player.is_grounded = false;
                player.jump_buffer = 0.0;
                player.velocity = Vec2::new(0.0, player.climb_dir * LADDER_CLIMB_SPEED);
                player.jump = None;
            }
            continue;
        }
        if player.drop_through_timer > 0.0 {
            player.on_ladder = false;
            player.velocity.y = 0.0;
            continue;
        }
        if player.jump_buffer > 0.0 && player.climb_dir <= 0.0 {
            player.on_ladder = false;
            player.velocity.y = player.jump_power;
            player.jump = Some(Jump { released: false});
            player.jump_buffer = 0.0;
            player.is_grounded = false;
            continue;
        }
        player.jump_buffer = 0.0;
        let Some(contact) = find_ladder(pos, half_size, &ladders) else {
            player.on_ladder = false;
            player.velocity.y = 0.0;
            continue;
        };
        if player.climb_dir < 0.0 && player.is_grounded {
            player.on_ladder = false;
            player.velocity.y = 0.0;
            continue;
        }
        if player.climb_dir > 0.0 && feet + LADDER_CLIMB_SPEED*dt >= contact.top - CONTACT_SKIN{
            transform.translation.y = contact.top+ half_size.y;
            player.on_ladder = false;
            player.velocity.y = 0.0;
            player.is_grounded = true;
            continue;
        }
        player.velocity = Vec2::new(0.0 , player.climb_dir * LADDER_CLIMB_SPEED);
        if rect_is_free(Vec2::new(contact.center_x, pos.y), half_size, &blocking) {
            transform.translation.x = contact.center_x;
        }
    }
}

// Debug çizimi fizikten ayrı: Gizmos kare başına çizilir, FixedUpdate'e ait değildir.
fn draw_player_debug(mut gizmos: Gizmos, query: Query<(&GlobalTransform, &Player)>) {
    for (global_transform, player) in &query {
        gizmos.rect_2d(
            bevy::math::Isometry2d::from_translation(global_transform.translation().truncate()),
            player.half_size * 2.0,
            Color::WHITE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colliders::Wall;

    const FIXED_DT: f32 = 1.0 / 64.0;

    // TransformPlugin YOK: GlobalTransform hiç yayılmaz. Bu, aynı karede birden
    // fazla FixedUpdate adımı koşmasını (GlobalTransform bayat) birebir taklit eder.
    fn physics_app() -> App {
        let mut app = App::new();
        let mut time = Time::<Fixed>::default();
        time.advance_by(std::time::Duration::from_secs_f32(FIXED_DT));
        app.insert_resource(time);
        app.add_systems(Update, player_physics_sweep);
        app
    }

    fn spawn_wall(app: &mut App, x: f32, y: f32) {
        app.world_mut().spawn((
            Wall,
            Transform::from_xyz(x, y, 0.0),
            GlobalTransform::from_xyz(x, y, 0.0),
        ));
    }

    // Zemin karolarının merkezi y = 0, üst kenarı y = 8.
    const FLOOR_TOP: f32 = 8.0;
    // Kabul bandı: ayaklar en az 3 tile'a çıkar, kafa 7 tile'lık tavanın altında kalır.
    const JUMP_APEX_MIN: f32 = 3.0 * TILE;
    const JUMP_APEX_MAX: f32 = 7.0 * TILE - 2.0 * PLAYER_HALF_SIZE.y;

    struct JumpTrace {
        apex: f32,         // ayakların zeminden en yüksek noktası (px)
        time_to_apex: f32, // sn
        air_time: f32,     // sn
    }

    // Yerçekimi + fizik gerçek sırasıyla, boş dünya.
    fn chain_app() -> App {
        let mut app = App::new();
        let mut time = Time::<Fixed>::default();
        time.advance_by(std::time::Duration::from_secs_f32(FIXED_DT));
        app.insert_resource(time);
        app.add_systems(
            Update,
            (player_gravity_and_jump, player_physics_sweep).chain(),
        );
        app
    }

    fn spawn_platform(app: &mut App, x: f32, y: f32) {
        app.world_mut().spawn((
            crate::colliders::Platform,
            Transform::from_xyz(x, y, 0.0),
            GlobalTransform::from_xyz(x, y, 0.0),
        ));
    }

    // 9 tile genişliğinde düz zemin.
    fn jump_app() -> App {
        let mut app = chain_app();
        for i in -4..=4 {
            spawn_wall(&mut app, i as f32 * TILE, 0.0);
        }
        app
    }

    // Zeminde duran oyuncuya tam zıplama yaptırır, yere inene kadar izler.
    fn simulate_full_jump(app: &mut App) -> JumpTrace {
        let half_size = Player::default().half_size;
        let player = app
            .world_mut()
            .spawn((
                Player {
                    is_grounded: true,
                    jump_buffer: 0.15,
                    ..default()
                },
                Transform::from_xyz(0.0, FLOOR_TOP + half_size.y, 0.0),
                GlobalTransform::default(),
            ))
            .id();

        let mut apex = 0.0;
        let mut apex_step = 0;
        for step in 1..=600 {
            app.update();
            let y = app.world().get::<Transform>(player).unwrap().translation.y;
            let feet = y - half_size.y - FLOOR_TOP;
            if feet > apex {
                apex = feet;
                apex_step = step;
            }
            if app.world().get::<Player>(player).unwrap().is_grounded {
                return JumpTrace {
                    apex,
                    time_to_apex: apex_step as f32 * FIXED_DT,
                    air_time: step as f32 * FIXED_DT,
                };
            }
        }
        panic!("Oyuncu 600 adımda yere inmedi");
    }

    #[test]
    fn test_jump_formulas_match_design_height_and_time() {
        for (height, time_to_apex) in [(48.0, 0.27), (96.0, 0.4), (32.0, 0.2)] {
            let v = jump_velocity(height, time_to_apex);
            let g = jump_gravity(height, time_to_apex);

            assert!(
                v > 0.0 && g > 0.0,
                "Hız ve yerçekimi pozitif olmalı: v = {}, g = {}",
                v,
                g
            );
            assert!(
                (v * v / (2.0 * g) - height).abs() < 1e-3,
                "v²/2g = {} olmalı, çıkan {}",
                height,
                v * v / (2.0 * g)
            );
            assert!(
                (v / g - time_to_apex).abs() < 1e-4,
                "v/g = {} olmalı, çıkan {}",
                time_to_apex,
                v / g
            );
        }
    }

    #[test]
    fn test_jump_full_jump_reaches_three_tiles() {
        let mut app = jump_app();
        let trace = simulate_full_jump(&mut app);

        assert!(
            trace.apex >= JUMP_APEX_MIN && trace.apex < JUMP_APEX_MAX,
            "Ayak tepe noktası [{}, {}) px bandında olmalı, çıkan {} px ({} tile)",
            JUMP_APEX_MIN,
            JUMP_APEX_MAX,
            trace.apex,
            trace.apex / TILE
        );
    }

    #[test]
    fn test_jump_does_not_touch_ceiling_of_seven_tile_corridor() {
        let mut open = jump_app();
        let open_apex = simulate_full_jump(&mut open).apex;

        // Tavanın alt kenarı zeminin 7 tile üstünde.
        let mut corridor = jump_app();
        for i in -4..=4 {
            spawn_wall(
                &mut corridor,
                i as f32 * TILE,
                FLOOR_TOP + 7.0 * TILE + TILE / 2.0,
            );
        }
        let corridor_apex = simulate_full_jump(&mut corridor).apex;

        assert_eq!(
            corridor_apex, open_apex,
            "7 tile'lık koridorda zıplama tavana çarpıp kısaldı"
        );
        assert!(
            corridor_apex >= JUMP_APEX_MIN,
            "Koridorda tepe noktası çok alçak: {} px",
            corridor_apex
        );
    }

    // Salih'e bildirilecek ölçümler: cargo test jump_measurements -- --nocapture
    #[test]
    fn test_jump_measurements_report() {
        let mut app = jump_app();
        let trace = simulate_full_jump(&mut app);
        let distance = Player::default().speed * trace.air_time;

        println!(
            "ÖLÇÜM | tepe: {:.2} px ({:.2} tile) | tepeye çıkış: {:.3} sn | havada: {:.3} sn | yatay yol: {:.1} px ({:.2} tile)",
            trace.apex,
            trace.apex / TILE,
            trace.time_to_apex,
            trace.air_time,
            distance,
            distance / TILE
        );
    }

    // Koşarak son anda zıplayan oyuncunun aşabildiği en geniş boşluk (px).
    // with_ledge: tutunma sistemi de koşar ve oyuncu yön tuşuna basılı tutar; karşı taraf
    // aşağı doğru dolu bir duvardır (kısa düşen oyuncu yüzüne çarpıp kenarı yakalayabilir).
    fn max_jumpable_gap(with_ledge: bool) -> f32 {
        let half_size = Player::default().half_size;
        let speed = Player::default().speed;
        let edge = TILE / 2.0; // yakın zeminin sağ kenarı
        let mut best = 0.0;

        for gap_px in 1..=200 {
            let gap = gap_px as f32;
            let mut app = chain_app();
            if with_ledge {
                app.add_systems(Update, player_ledge_climb.after(player_physics_sweep));
            }
            for i in -6..=0 {
                spawn_wall(&mut app, i as f32 * TILE, 0.0);
            }
            for i in 0..8 {
                let rows = if with_ledge { 8 } else { 1 };
                for row in 0..rows {
                    spawn_wall(&mut app, edge + gap + TILE / 2.0 + i as f32 * TILE, -(row as f32) * TILE);
                }
            }
            let player = app
                .world_mut()
                .spawn((
                    Player {
                        is_grounded: true,
                        velocity: Vec2::new(speed, 0.0),
                        ..default()
                    },
                    Transform::from_xyz(-40.0, FLOOR_TOP + half_size.y, 0.0),
                    GlobalTransform::default(),
                ))
                .id();

            let mut jumped = false;
            for _ in 0..400 {
                let x = app.world().get::<Transform>(player).unwrap().translation.x;
                let mut state = app.world_mut().get_mut::<Player>(player).unwrap();
                state.velocity.x = speed;
                state.move_dir = 1.0;
                // Bir sonraki adımda ayak zeminden çıkacaksa: son zıplama fırsatı.
                if !jumped && x - half_size.x + speed * FIXED_DT >= edge {
                    state.jump_buffer = 0.15;
                    jumped = true;
                }
                app.update();

                let pos = app.world().get::<Transform>(player).unwrap().translation;
                let grounded = app.world().get::<Player>(player).unwrap().is_grounded;
                let feet = pos.y - half_size.y;
                let fall_limit = if with_ledge { LEDGE_MAX_RISE + TILE } else { 1.0 };
                if feet < FLOOR_TOP - fall_limit {
                    break; // boşluğa düştü
                }
                if jumped && grounded && feet > FLOOR_TOP - 0.5 && pos.x + half_size.x > edge + gap {
                    best = gap;
                    break;
                }
            }
        }
        best
    }

    #[test]
    fn test_jump_gap_measurement_report() {
        let gap = max_jumpable_gap(false);
        let gap_with_ledge = max_jumpable_gap(true);
        println!(
            "ÖLÇÜM | atlanabilen en geniş boşluk: {:.0} px ({:.2} tile) | tutunmayla: {:.0} px ({:.2} tile)",
            gap,
            gap / TILE,
            gap_with_ledge,
            gap_with_ledge / TILE
        );
        assert!(
            gap_with_ledge >= gap,
            "Tutunma yatay erişimi kısaltmamalı: {} px < {} px",
            gap_with_ledge,
            gap
        );
        assert!(
            gap >= TILE,
            "Oyuncu 1 tile'lık boşluğu bile atlayamıyor: {} px",
            gap
        );
    }

    // Platform sırası: merkez y = 160, üst kenar y = 168. Altında duvar zemin (üst kenar y = 8).
    const PLATFORM_Y: f32 = 160.0;
    const PLATFORM_TOP: f32 = PLATFORM_Y + TILE / 2.0;

    fn drop_app() -> App {
        let mut app = jump_app();
        for i in -2..=2 {
            spawn_platform(&mut app, i as f32 * TILE, PLATFORM_Y);
        }
        app
    }

    // Oyuncuyu ayakları `feet_y` hizasında, yerde ve verilen inme sayacıyla doğurur,
    // `steps` adım koşturur ve son (y, Player durumu) ikilisini döndürür.
    fn run_standing_player(
        app: &mut App,
        feet_y: f32,
        drop_through_timer: f32,
        steps: usize,
    ) -> (f32, bool, f32) {
        let half_size = Player::default().half_size;
        let player = app
            .world_mut()
            .spawn((
                Player {
                    is_grounded: true,
                    drop_through_timer,
                    ..default()
                },
                Transform::from_xyz(0.0, feet_y + half_size.y, 0.0),
                GlobalTransform::default(),
            ))
            .id();
        for _ in 0..steps {
            app.update();
        }
        let y = app.world().get::<Transform>(player).unwrap().translation.y;
        let state = app.world().get::<Player>(player).unwrap();
        (y - half_size.y, state.is_grounded, state.drop_through_timer)
    }

    #[test]
    fn test_drop_platform_holds_player_without_drop_request() {
        let mut app = drop_app();
        let (feet, grounded, _) = run_standing_player(&mut app, PLATFORM_TOP, 0.0, 60);

        assert!(grounded, "İstek yokken oyuncu platformda kalmalı");
        assert!(
            (feet - PLATFORM_TOP).abs() < 0.1,
            "Oyuncu platformdan kaydı, ayak y = {}",
            feet
        );
    }

    #[test]
    fn test_drop_request_falls_through_platform_to_floor() {
        let mut app = drop_app();
        let (feet, grounded, _) =
            run_standing_player(&mut app, PLATFORM_TOP, DROP_THROUGH_TIME, 200);

        assert!(grounded, "Oyuncu alttaki zemine inmiş olmalı");
        assert!(
            (feet - FLOOR_TOP).abs() < 0.1,
            "Oyuncu zemine inmeliydi (y ~ {}), ayak y = {}",
            FLOOR_TOP,
            feet
        );
    }

    #[test]
    fn test_drop_request_lands_on_lower_platform() {
        let mut app = drop_app();
        // 5 tile aşağıda ikinci platform sırası: üst kenar y = 88.
        let lower_top = PLATFORM_TOP - 5.0 * TILE;
        for i in -2..=2 {
            spawn_platform(&mut app, i as f32 * TILE, PLATFORM_Y - 5.0 * TILE);
        }
        let (feet, grounded, _) =
            run_standing_player(&mut app, PLATFORM_TOP, DROP_THROUGH_TIME, 200);

        assert!(grounded, "Oyuncu alttaki platforma inmiş olmalı");
        assert!(
            (feet - lower_top).abs() < 0.1,
            "Sayaç bitince alttaki platform tutmalı (y ~ {}), ayak y = {}",
            lower_top,
            feet
        );
    }

    #[test]
    fn test_drop_request_does_not_pass_through_wall_floor() {
        let mut app = jump_app();
        let (feet, grounded, _) = run_standing_player(&mut app, FLOOR_TOP, DROP_THROUGH_TIME, 60);

        assert!(grounded, "Duvar zeminde oyuncu yerde kalmalı");
        assert!(
            (feet - FLOOR_TOP).abs() < 0.1,
            "Oyuncu duvar zeminden geçmemeli, ayak y = {}",
            feet
        );
    }

    #[test]
    fn test_drop_timer_expires() {
        let mut app = jump_app();
        let (_, _, timer) = run_standing_player(&mut app, FLOOR_TOP, DROP_THROUGH_TIME, 60);

        assert!(
            timer <= 0.0,
            "Sayaç {} sn sonra bitmiş olmalı, kalan {}",
            DROP_THROUGH_TIME,
            timer
        );
    }

    fn input_app(keys: &[KeyCode]) -> (App, Entity) {
        let mut app = App::new();
        let mut keyboard = ButtonInput::<KeyCode>::default();
        for key in keys {
            keyboard.press(*key);
        }
        app.insert_resource(keyboard);
        app.add_systems(Update, player_input);
        let player = app
            .world_mut()
            .spawn((Player::default(), Transform::default()))
            .id();
        (app, player)
    }

    #[test]
    fn test_drop_input_down_plus_jump_requests_drop_instead_of_jump() {
        for down in [KeyCode::KeyS, KeyCode::ArrowDown] {
            let (mut app, player) = input_app(&[down, KeyCode::Space]);
            app.update();

            let state = app.world().get::<Player>(player).unwrap();
            assert_eq!(
                state.drop_through_timer, DROP_THROUGH_TIME,
                "{:?} + Space inme isteği yazmalı",
                down
            );
            assert_eq!(state.jump_buffer, 0.0, "{:?} + Space zıplatmamalı", down);
        }
    }

    #[test]
    fn test_drop_input_jump_alone_still_buffers_jump() {
        let (mut app, player) = input_app(&[KeyCode::Space]);
        app.update();

        let state = app.world().get::<Player>(player).unwrap();
        assert_eq!(
            state.jump_buffer, 0.15,
            "Tek başına Space zıplama isteği yazmalı"
        );
        assert_eq!(
            state.drop_through_timer, 0.0,
            "Tek başına Space inme isteği yazmamalı"
        );
    }

    // ---------------------------------------------------------------- Kenara tutunma

    const H: Vec2 = PLAYER_HALF_SIZE;
    // Tek karo: x 40..56, y 40..56. Oyuncu solunda, ön yüzü karoya 0.01 px.
    const LEDGE_TILE: Rect = Rect {
        min: Vec2::new(40.0, 40.0),
        max: Vec2::new(56.0, 56.0),
    };

    // Ayakları karonun üstünden `rise` px aşağıda, karonun solunda duran oyuncunun merkezi.
    fn pos_left_of_tile(rise: f32) -> Vec2 {
        Vec2::new(LEDGE_TILE.min.x - H.x - 0.01, LEDGE_TILE.max.y - rise + H.y)
    }

    #[test]
    fn test_ledge_target_wall_corner_within_reach() {
        let tiles = [LEDGE_TILE];
        let target = find_ledge_target(pos_left_of_tile(20.0), H, 1.0, &tiles, &tiles)
            .expect("Göğüs hizasındaki köşe yakalanmalı");

        assert!(
            (target.x - (LEDGE_TILE.min.x + H.x)).abs() < 1e-3,
            "Hedef x kenarın hemen içi olmalı, çıkan {}",
            target.x
        );
        assert!(
            (target.y - (LEDGE_TILE.max.y + H.y)).abs() < 1e-3,
            "Hedefte ayaklar karonun üstünde olmalı, çıkan {}",
            target.y
        );
    }

    #[test]
    fn test_ledge_target_mirrors_when_facing_left() {
        let tiles = [LEDGE_TILE];
        let pos = Vec2::new(LEDGE_TILE.max.x + H.x + 0.01, LEDGE_TILE.max.y - 20.0 + H.y);
        let target =
            find_ledge_target(pos, H, -1.0, &tiles, &tiles).expect("Sola bakarken de yakalanmalı");

        assert!(
            (target.x - (LEDGE_TILE.max.x - H.x)).abs() < 1e-3,
            "Hedef x sağ kenarın hemen içi olmalı, çıkan {}",
            target.x
        );
    }

    #[test]
    fn test_ledge_target_none_when_out_of_vertical_window() {
        let tiles = [LEDGE_TILE];

        assert!(
            find_ledge_target(
                pos_left_of_tile(LEDGE_MAX_RISE - 1.0),
                H,
                1.0,
                &tiles,
                &tiles
            )
            .is_some(),
            "3 tile'ın hemen altı yakalanmalı"
        );
        assert!(
            find_ledge_target(
                pos_left_of_tile(LEDGE_MAX_RISE + 1.0),
                H,
                1.0,
                &tiles,
                &tiles
            )
            .is_none(),
            "3 tile'dan yüksek kenar yakalanmamalı"
        );
        assert!(
            find_ledge_target(pos_left_of_tile(-1.0), H, 1.0, &tiles, &tiles).is_none(),
            "Ayakların altındaki kenar yakalanmamalı"
        );
    }

    #[test]
    fn test_ledge_target_none_when_out_of_horizontal_reach() {
        let tiles = [LEDGE_TILE];
        let far = pos_left_of_tile(20.0) - Vec2::new(LEDGE_GRAB_REACH + 3.0, 0.0);

        assert!(
            find_ledge_target(far, H, 1.0, &tiles, &tiles).is_none(),
            "Uzaktaki kenar yakalanmamalı"
        );
        assert!(
            find_ledge_target(pos_left_of_tile(20.0), H, -1.0, &tiles, &tiles).is_none(),
            "Arkadaki kenar yakalanmamalı"
        );
        assert!(
            find_ledge_target(pos_left_of_tile(20.0), H, 0.0, &tiles, &tiles).is_none(),
            "Yön yokken yakalanmamalı"
        );
    }

    #[test]
    fn test_ledge_target_none_without_standing_room() {
        let above = |tiles_up: f32| {
            Rect::from_center_size(
                LEDGE_TILE.center() + Vec2::new(0.0, tiles_up * TILE),
                Vec2::splat(TILE),
            )
        };
        // Karonun hemen üstü dolu: bu bir köşe değil, duvarın ortası.
        let wall_middle = [LEDGE_TILE, above(1.0)];
        assert!(
            find_ledge_target(pos_left_of_tile(20.0), H, 1.0, &[LEDGE_TILE], &wall_middle)
                .is_none(),
            "Üstü dolu karo yakalanmamalı"
        );

        // Üstte 3 tile boşluk: 3.8 tile'lık oyuncu sığmaz. 4 tile boşluk: sığar.
        let low_ceiling = [LEDGE_TILE, above(4.0)];
        let high_ceiling = [LEDGE_TILE, above(5.0)];
        assert!(
            find_ledge_target(pos_left_of_tile(20.0), H, 1.0, &[LEDGE_TILE], &low_ceiling)
                .is_none(),
            "3 tile boşluğa tutunulmamalı"
        );
        assert!(
            find_ledge_target(pos_left_of_tile(20.0), H, 1.0, &[LEDGE_TILE], &high_ceiling)
                .is_some(),
            "4 tile boşluğa tutunulmalı"
        );
    }

    #[test]
    fn test_ledge_target_none_when_path_above_player_is_blocked() {
        // Oyuncunun kendi sütununda, tırmanırken geçeceği yükseklikte bir engel.
        let pos = pos_left_of_tile(20.0);
        let overhang = Rect::from_center_size(
            Vec2::new(pos.x, LEDGE_TILE.max.y + 2.0 * TILE),
            Vec2::splat(TILE),
        );

        assert!(
            find_ledge_target(pos, H, 1.0, &[LEDGE_TILE], &[LEDGE_TILE, overhang]).is_none(),
            "Yukarı çıkış yolu kapalıyken tutunulmamalı"
        );
    }

    #[test]
    fn test_ledge_target_none_when_left_ledge_is_out_of_reach() {
        // Sola bakarken, sağ kenarı oyuncunun sol yüzünden 5 px uzakta olan karo.
        let tiles = [LEDGE_TILE];
        let pos = Vec2::new(LEDGE_TILE.max.x + H.x + 5.0, LEDGE_TILE.max.y - 20.0 + H.y);

        assert!(
            find_ledge_target(pos, H, -1.0, &tiles, &tiles).is_none(),
            "Soldaki uzak kenar yakalanmamalı"
        );
    }

    #[test]
    fn test_ledge_target_none_when_path_is_blocked_near_head_height() {
        // Engel, tırmanış bittiğinde kafanın olacağı yükseklikte (karonun üstünden 3-4 tile yukarıda).
        let pos = pos_left_of_tile(20.0);
        let overhang = Rect::from_center_size(
            Vec2::new(pos.x, LEDGE_TILE.max.y + 3.5 * TILE),
            Vec2::splat(TILE),
        );

        assert!(
            find_ledge_target(pos, H, 1.0, &[LEDGE_TILE], &[LEDGE_TILE, overhang]).is_none(),
            "Kafa hizasındaki engel yolu kapatmalı"
        );
    }

    #[test]
    fn test_ledge_target_ignores_floor_below_the_ledge_top() {
        // Oyuncunun hemen altındaki zemin, yukarı çıkış yolunu kapatmaz.
        let pos = pos_left_of_tile(10.0);
        let feet = pos.y - H.y;
        let floor =
            Rect::from_center_size(Vec2::new(pos.x, feet - 2.0 - TILE / 2.0), Vec2::splat(TILE));

        assert!(
            find_ledge_target(pos, H, 1.0, &[LEDGE_TILE], &[LEDGE_TILE, floor]).is_some(),
            "Ayakların altındaki zemin tutunmayı engellememeli"
        );
    }

    #[test]
    fn test_ledge_target_uses_the_given_half_size() {
        // Küçük kutu (8x8 yarı boyut), ayakları karonun üstünden 30 px aşağıda.
        let small = Vec2::splat(8.0);
        let pos = Vec2::new(
            LEDGE_TILE.min.x - small.x - 0.01,
            LEDGE_TILE.max.y - 30.0 + small.y,
        );
        let target = find_ledge_target(pos, small, 1.0, &[LEDGE_TILE], &[LEDGE_TILE])
            .expect("Verilen kutu boyutuna göre kenar erişimde");

        assert!(
            (target.y - (LEDGE_TILE.max.y + small.y)).abs() < 1e-3,
            "Hedef verilen kutu boyutuna göre hesaplanmalı, çıkan y = {}",
            target.y
        );
    }

    #[test]
    fn test_ledge_target_prefers_lowest_candidate() {
        // Aynı sütunda iki platform karosu: ikisi de geçerli, alçak olan seçilmeli.
        let low = LEDGE_TILE;
        let high = Rect::from_center_size(
            LEDGE_TILE.center() + Vec2::new(0.0, TILE),
            Vec2::splat(TILE),
        );
        let pos = pos_left_of_tile(10.0);

        for grabbable in [[low, high], [high, low]] {
            let target = find_ledge_target(pos, H, 1.0, &grabbable, &[])
                .expect("Platform kenarı yakalanmalı");
            assert!(
                (target.y - (low.max.y + H.y)).abs() < 1e-3,
                "Alçak kenar seçilmeli, çıkan y = {}",
                target.y
            );
        }
    }

    // Blokların sol kenarı x = 40. Zemin üstü y = 8.
    const BLOCK_LEFT: f32 = 40.0;

    fn ledge_app() -> App {
        let mut app = App::new();
        let mut time = Time::<Fixed>::default();
        time.advance_by(std::time::Duration::from_secs_f32(FIXED_DT));
        app.insert_resource(time);
        app.add_systems(
            Update,
            (
                player_gravity_and_jump,
                player_physics_sweep,
                player_ledge_climb,
            )
                .chain(),
        );
        for i in -8..=12 {
            spawn_wall(&mut app, i as f32 * TILE, 0.0);
        }
        app
    }

    // Zeminin üstünde, 4 tile genişliğinde, `height` tile yüksekliğinde karo bloğu.
    fn spawn_block(app: &mut App, height: i32, spawn_tile: fn(&mut App, f32, f32)) {
        for col in 0..4 {
            for row in 1..=height {
                spawn_tile(
                    app,
                    BLOCK_LEFT + TILE / 2.0 + col as f32 * TILE,
                    row as f32 * TILE,
                );
            }
        }
    }

    struct LedgeOutcome {
        feet: f32, // son ayak yüksekliği (zeminden, px)
        x: f32,    // son merkez x
        grounded: bool,
        climbed: bool,   // herhangi bir adımda tırmanış başladı mı
        climb_time: f32, // tırmanışta geçen süre (sn)
    }

    // Oyuncu `start_x`'te yerden zıplar ve `move_dir` yönüne basılı tutar.
    // `interrupt_after`: tırmanış başladıktan kaç adım sonra hasar taklidi yapılacağı.
    fn attempt_ledge(
        app: &mut App,
        start_x: f32,
        move_dir: f32,
        interrupt_after: Option<usize>,
    ) -> LedgeOutcome {
        let speed = Player::default().speed;
        let player = app
            .world_mut()
            .spawn((
                Player {
                    is_grounded: true,
                    jump_buffer: 0.15,
                    ..default()
                },
                Transform::from_xyz(start_x, FLOOR_TOP + H.y, 0.0),
                GlobalTransform::default(),
            ))
            .id();

        let mut climb_steps = 0;
        let mut was_airborne = false;
        let mut landed = false;
        for _ in 0..300 {
            {
                // player_input'un yaptığını taklit et; bir yere inince tuşu bırak.
                let dir = if landed { 0.0 } else { move_dir };
                let mut state = app.world_mut().get_mut::<Player>(player).unwrap();
                state.move_dir = dir;
                state.velocity.x = dir * speed;
            }
            app.update();
            let mut state = app.world_mut().get_mut::<Player>(player).unwrap();
            was_airborne |= !state.is_grounded;
            landed |= was_airborne && state.is_grounded && state.ledge_climb.is_none();
            if state.ledge_climb.is_some() {
                climb_steps += 1;
                if interrupt_after == Some(climb_steps) {
                    state.interrupt_ledge_climb();
                }
            }
        }

        let pos = app.world().get::<Transform>(player).unwrap().translation;
        let state = app.world().get::<Player>(player).unwrap();
        LedgeOutcome {
            feet: pos.y - H.y - FLOOR_TOP,
            x: pos.x,
            grounded: state.is_grounded,
            climbed: climb_steps > 0,
            climb_time: climb_steps as f32 * FIXED_DT,
        }
    }

    // Bloğun soluna yapışık başlangıç konumu.
    const BESIDE_BLOCK: f32 = BLOCK_LEFT - PLAYER_HALF_SIZE.x - 1.0;

    #[test]
    fn test_ledge_six_tile_wall_is_climbed() {
        let mut app = ledge_app();
        spawn_block(&mut app, 6, spawn_wall);
        let out = attempt_ledge(&mut app, BESIDE_BLOCK, 1.0, None);

        assert!(out.climbed, "6 tile'lık kenara tutunulmalı");
        assert!(out.grounded, "Tırmanış sonunda oyuncu ayakta olmalı");
        assert!(
            (out.feet - 6.0 * TILE).abs() < 0.1,
            "Oyuncu 6 tile'lık bloğun üstünde olmalı, ayak = {} px",
            out.feet
        );
        assert!(
            out.x > BLOCK_LEFT,
            "Oyuncu bloğun üstüne geçmiş olmalı, x = {}",
            out.x
        );
    }

    #[test]
    fn test_ledge_seven_tile_wall_is_not_climbed() {
        let mut app = ledge_app();
        spawn_block(&mut app, 7, spawn_wall);
        let out = attempt_ledge(&mut app, BESIDE_BLOCK, 1.0, None);

        assert!(!out.climbed, "7 tile'lık kenara tutunulmamalı");
        assert!(
            out.feet.abs() < 0.1,
            "Oyuncu zemine geri inmeli, ayak = {} px",
            out.feet
        );
    }

    #[test]
    fn test_ledge_three_tile_wall_needs_no_climb() {
        let mut app = ledge_app();
        spawn_block(&mut app, 3, spawn_wall);
        let out = attempt_ledge(&mut app, BESIDE_BLOCK, 1.0, None);

        assert!(
            !out.climbed,
            "Zıplamanın yettiği 3 tile'lık kenarda tırmanış başlamamalı"
        );
        assert!(
            (out.feet - 3.0 * TILE).abs() < 0.1,
            "Oyuncu 3 tile'lık bloğa doğrudan basmalı, ayak = {} px",
            out.feet
        );
    }

    #[test]
    fn test_ledge_platform_edge_is_climbed() {
        let mut app = ledge_app();
        // 5 tile yüksekte tek sıra platform. Oyuncu tepe noktasında kenara varacak kadar geriden başlar.
        for col in 0..4 {
            spawn_platform(
                &mut app,
                BLOCK_LEFT + TILE / 2.0 + col as f32 * TILE,
                5.0 * TILE,
            );
        }
        let out = attempt_ledge(&mut app, BESIDE_BLOCK - 24.0, 1.0, None);

        assert!(out.climbed, "Platform kenarına tutunulmalı");
        assert!(
            (out.feet - 5.0 * TILE).abs() < 0.1,
            "Oyuncu platformun üstünde olmalı, ayak = {} px",
            out.feet
        );
    }

    #[test]
    fn test_ledge_requires_direction_key_toward_wall() {
        let mut app = ledge_app();
        spawn_block(&mut app, 6, spawn_wall);
        let out = attempt_ledge(&mut app, BESIDE_BLOCK, 0.0, None);

        assert!(!out.climbed, "Yön tuşu basılı değilken tutunma olmamalı");
        assert!(
            out.feet.abs() < 0.1,
            "Oyuncu zemine geri inmeli, ayak = {} px",
            out.feet
        );
    }

    #[test]
    fn test_ledge_no_grab_without_room_on_top() {
        let mut app = ledge_app();
        spawn_block(&mut app, 5, spawn_wall);
        // Bloğun üstünde yalnız 3 tile boşluk bırakan tavan.
        for col in 0..4 {
            spawn_wall(
                &mut app,
                BLOCK_LEFT + TILE / 2.0 + col as f32 * TILE,
                9.0 * TILE,
            );
        }
        let out = attempt_ledge(&mut app, BESIDE_BLOCK, 1.0, None);

        assert!(
            !out.climbed,
            "Üstünde oyuncunun sığmadığı kenara tutunulmamalı"
        );
    }

    #[test]
    fn test_ledge_interrupt_drops_player_back_to_floor() {
        let mut app = ledge_app();
        spawn_block(&mut app, 6, spawn_wall);
        // Tırmanışın 4. adımında hasar: oyuncu yön tuşuna basmaya devam etse de düşmeli.
        let out = attempt_ledge(&mut app, BESIDE_BLOCK, 1.0, Some(4));

        assert!(out.climbed, "Önce tutunma başlamış olmalı");
        assert!(out.grounded, "Oyuncu yere inmiş olmalı");
        assert!(
            out.feet.abs() < 0.1,
            "Kesilen tırmanıştan sonra oyuncu zemine düşmeli, ayak = {} px",
            out.feet
        );
    }

    // Salih'e bildirilecek ölçüm: cargo test ledge_measurement -- --nocapture
    #[test]
    fn test_ledge_measurement_climb_time() {
        let mut app = ledge_app();
        spawn_block(&mut app, 6, spawn_wall);
        let out = attempt_ledge(&mut app, BESIDE_BLOCK, 1.0, None);

        println!("ÖLÇÜM | tutunup çıkma süresi: {:.3} sn", out.climb_time);
        assert!(
            (out.climb_time - LEDGE_CLIMB_TIME).abs() < 0.05,
            "Tırmanış yaklaşık {} sn sürmeli, çıkan {} sn",
            LEDGE_CLIMB_TIME,
            out.climb_time
        );
    }

    // ---------------------------------------------------------------- Yuvarlanma (roll)

    const R: Vec2 = ROLL_HALF_SIZE;
    // Bir fizik adımında yuvarlanmanın kat ettiği yol (px).
    const ROLL_STEP: f32 = ROLL_SPEED * FIXED_DT;
    // 64 Hz'te süre adıma yuvarlanır: roll en fazla bir adım uzun sürer, bir adımlık yol fazla gider.
    const ROLL_TIME_TOLERANCE: f32 = FIXED_DT + 1e-4;
    const ROLL_DISTANCE_TOLERANCE: f32 = ROLL_STEP + 0.01;

    #[test]
    fn test_roll_stand_up_fits_in_open_space_and_keeps_feet() {
        let pos = Vec2::new(50.0, 100.0 + R.y);
        let stand = stand_up_position(pos, R, H, &[]).expect("Boşlukta ayağa kalkılmalı");

        assert!(
            (stand.x - pos.x).abs() < 1e-4,
            "Ayağa kalkınca x değişmemeli: beklenen {}, çıkan {}",
            pos.x,
            stand.x
        );
        assert!(
            (stand.y - (100.0 + H.y)).abs() < 1e-3,
            "Merkez yükseklik farkı kadar yukarı çıkmalı: beklenen {}, çıkan {}",
            100.0 + H.y,
            stand.y
        );
        assert!(
            ((stand.y - H.y) - (pos.y - R.y)).abs() < 1e-3,
            "Ayak yüksekliği korunmalı: beklenen {}, çıkan {}",
            pos.y - R.y,
            stand.y - H.y
        );
    }

    #[test]
    fn test_roll_stand_up_none_under_low_ceiling() {
        let feet = 100.0;
        let pos = Vec2::new(50.0, feet + R.y);
        // Alt kenarı ayakların `gap` tile üstünde olan tavan karosu, `dx` px yana kaymış.
        let ceiling = |gap: f32, dx: f32| {
            Rect::from_center_size(
                Vec2::new(pos.x + dx, feet + gap * TILE + TILE / 2.0),
                Vec2::splat(TILE),
            )
        };

        assert!(
            stand_up_position(pos, R, H, &[ceiling(2.0, 0.0)]).is_none(),
            "2 tile'lık tavanın altında 3.8 tile'lık oyuncu ayağa kalkmamalı"
        );
        assert!(
            stand_up_position(pos, R, H, &[ceiling(3.0, 0.0)]).is_none(),
            "3 tile'lık tavanın altında 3.8 tile'lık oyuncu ayağa kalkmamalı"
        );
        assert!(
            stand_up_position(pos, R, H, &[ceiling(4.0, 0.0)]).is_some(),
            "4 tile'lık tavanın altında 3.8 tile'lık oyuncu ayağa kalkmalı"
        );
        // Tavan yalnızca kutunun kenarına biniyor (merkezin üstü boş): yine sığmaz.
        assert!(
            stand_up_position(pos, R, H, &[ceiling(2.0, 18.0)]).is_none(),
            "Kutunun kenarına binen tavan da ayağa kalkmayı engellemeli"
        );
        // Engel listesinde sırası önemli değil: biri bile çakışıyorsa None.
        let far = Rect::from_center_size(Vec2::new(500.0, 500.0), Vec2::splat(TILE));
        assert!(
            stand_up_position(pos, R, H, &[far, ceiling(2.0, 0.0)]).is_none(),
            "Listedeki herhangi bir engel ayağa kalkmayı engellemeli"
        );
        assert!(
            stand_up_position(pos, R, H, &[ceiling(2.0, 0.0), far]).is_none(),
            "Listedeki herhangi bir engel ayağa kalkmayı engellemeli"
        );
    }

    #[test]
    fn test_roll_stand_up_uses_the_given_half_sizes() {
        // Küçük kutular: yuvarlanan 4x4, ayakta 4x10 yarı boyut. Ayaklar y = 100.
        let roll_half = Vec2::splat(4.0);
        let stand_half = Vec2::new(4.0, 10.0);
        let pos = Vec2::new(0.0, 100.0 + roll_half.y);
        // Alt kenarı y = 124: 20 px'lik kutu sığar, 60.8 px'lik PLAYER_HALF_SIZE kutusu sığmaz.
        let ceiling = Rect::from_center_size(Vec2::new(0.0, 132.0), Vec2::splat(TILE));

        let stand = stand_up_position(pos, roll_half, stand_half, &[ceiling])
            .expect("Verilen ayakta kutusu (20 px) 24 px'lik boşluğa sığar");
        assert!(
            (stand.y - 110.0).abs() < 1e-3,
            "Merkez verilen boyutlara göre hesaplanmalı: beklenen 110, çıkan {}",
            stand.y
        );

        // Tersi: PLAYER_HALF_SIZE sığardı ama verilen dev kutu (yarı boyut 40x40) sığmaz.
        let high_ceiling = Rect::from_center_size(
            Vec2::new(0.0, 100.0 + 4.0 * TILE + TILE / 2.0),
            Vec2::splat(TILE),
        );
        assert!(
            stand_up_position(Vec2::new(0.0, 100.0 + R.y), R, H, &[high_ceiling]).is_some(),
            "Kontrol: oyuncu kutusu 4 tile'lık boşluğa sığar"
        );
        assert!(
            stand_up_position(
                Vec2::new(0.0, 100.0 + R.y),
                R,
                Vec2::splat(40.0),
                &[high_ceiling]
            )
            .is_none(),
            "80 px'lik kutu 64 px'lik boşluğa sığmamalı (stand_half kullanılmalı)"
        );

        // roll_half da verilen değerden okunmalı: ayaklar pos.y - roll_half.y'dedir.
        let tall_roll = Vec2::new(4.0, 20.0);
        let stand = stand_up_position(
            Vec2::new(0.0, 100.0 + tall_roll.y),
            tall_roll,
            Vec2::new(4.0, 30.0),
            &[],
        )
        .unwrap();
        assert!(
            (stand.y - 130.0).abs() < 1e-3,
            "Ayaklar verilen roll_half'a göre bulunmalı: beklenen 130, çıkan {}",
            stand.y
        );
    }

    #[test]
    fn test_roll_stand_up_touching_edges_is_not_a_collision() {
        let feet = 100.0;
        let pos = Vec2::new(50.0, feet + R.y);
        let floor = Rect::from_center_size(Vec2::new(pos.x, feet - TILE / 2.0), Vec2::splat(TILE));
        let ceiling = Rect::from_center_size(
            Vec2::new(pos.x, feet + 2.0 * H.y + TILE / 2.0),
            Vec2::splat(TILE),
        );
        let left = Rect::from_center_size(
            Vec2::new(pos.x - H.x - TILE / 2.0, feet + H.y),
            Vec2::splat(TILE),
        );
        let right = Rect::from_center_size(
            Vec2::new(pos.x + H.x + TILE / 2.0, feet + H.y),
            Vec2::splat(TILE),
        );

        let stand = stand_up_position(pos, R, H, &[floor, ceiling, left, right]);
        assert!(
            stand.is_some(),
            "Zemine, tavana ve yan duvarlara kenar kenara temas ayağa kalkmayı engellememeli"
        );
    }

    // Gerçek zincir, player_roll yerinde: girdi -> roll -> yerçekimi -> fizik -> tutunma.
    fn roll_app() -> App {
        let mut app = App::new();
        let mut time = Time::<Fixed>::default();
        time.advance_by(std::time::Duration::from_secs_f32(FIXED_DT));
        app.insert_resource(time);
        app.insert_resource(ButtonInput::<KeyCode>::default());
        app.add_systems(
            Update,
            (
                player_input,
                player_roll,
                player_gravity_and_jump,
                player_physics_sweep,
                player_ledge_climb,
            )
                .chain(),
        );
        app
    }

    // Yalnızca player_roll: tek adımın yazdığı değerleri fizik karışmadan okumak için.
    fn roll_only_app() -> App {
        let mut app = App::new();
        let mut time = Time::<Fixed>::default();
        time.advance_by(std::time::Duration::from_secs_f32(FIXED_DT));
        app.insert_resource(time);
        app.add_systems(Update, player_roll);
        app
    }

    // Karo sütunları `from..=to`, karo merkezi y = `y`.
    fn spawn_floor(app: &mut App, from: i32, to: i32, y: f32) {
        for i in from..=to {
            spawn_wall(app, i as f32 * TILE, y);
        }
    }

    // Sol kenarı x = `left` olan, `cols` karo uzunluğunda alçak tavan: altında 2 tile boşluk kalır.
    fn spawn_low_ceiling(app: &mut App, left: f32, cols: i32) {
        for col in 0..cols {
            for row in 3..=5 {
                spawn_wall(
                    app,
                    left + TILE / 2.0 + col as f32 * TILE,
                    row as f32 * TILE,
                );
            }
        }
    }

    // Ayakları zeminde (y = FLOOR_TOP), yerde duran oyuncu.
    fn spawn_roller(app: &mut App, x: f32) -> Entity {
        app.world_mut()
            .spawn((
                Player {
                    is_grounded: true,
                    ..default()
                },
                Transform::from_xyz(x, FLOOR_TOP + H.y, 0.0),
                GlobalTransform::default(),
            ))
            .id()
    }

    fn press(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
    }

    fn release(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(key);
    }

    #[derive(Clone, Copy, Debug)]
    struct RollSample {
        x: f32,
        feet: f32, // dünya y'si, o anki half_size'a göre
        half: Vec2,
        rolling: bool,
        grounded: bool,
        cooldown: f32,
    }

    fn roll_sample(app: &App, player: Entity) -> RollSample {
        let pos = app.world().get::<Transform>(player).unwrap().translation;
        let state = app.world().get::<Player>(player).unwrap();
        RollSample {
            x: pos.x,
            feet: pos.y - state.half_size.y,
            half: state.half_size,
            rolling: state.roll.is_some(),
            grounded: state.is_grounded,
            cooldown: state.roll_cooldown,
        }
    }

    // Bir fizik adımı koşturur; InputPlugin'in yaptığı gibi just_pressed'i adım sonunda temizler.
    fn roll_step(app: &mut App, player: Entity) -> RollSample {
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        roll_sample(app, player)
    }

    fn roll_run(app: &mut App, player: Entity, steps: usize) -> Vec<RollSample> {
        (0..steps).map(|_| roll_step(app, player)).collect()
    }

    struct FlatRoll {
        start_x: f32,
        samples: Vec<RollSample>,
    }

    impl FlatRoll {
        fn rolling_steps(&self) -> usize {
            self.samples.iter().filter(|s| s.rolling).count()
        }
        fn duration(&self) -> f32 {
            self.rolling_steps() as f32 * FIXED_DT
        }
        // Yuvarlanırken kat edilen yol (işaretli): son yuvarlanma adımındaki x - başlangıç x.
        fn travelled(&self) -> f32 {
            self.samples
                .iter()
                .rev()
                .find(|s| s.rolling)
                .map_or(0.0, |s| s.x - self.start_x)
        }
        fn last(&self) -> RollSample {
            *self.samples.last().unwrap()
        }
    }

    // Düz zeminde (41 karo) x = 0'dan, verilen tuşlar basılıyken ShiftLeft ile yuvarlanır.
    fn roll_on_flat_ground(held: &[KeyCode], facing: f32) -> FlatRoll {
        let mut app = roll_app();
        spawn_floor(&mut app, -20, 20, 0.0);
        let player = spawn_roller(&mut app, 0.0);
        app.world_mut().get_mut::<Player>(player).unwrap().facing = facing;
        for key in held {
            press(&mut app, *key);
        }
        press(&mut app, KeyCode::ShiftLeft);
        FlatRoll {
            start_x: 0.0,
            samples: roll_run(&mut app, player, 60),
        }
    }

    #[test]
    fn test_roll_flat_ground_distance_is_about_five_tiles() {
        let roll = roll_on_flat_ground(&[], 1.0);

        assert!(
            roll.rolling_steps() > 0,
            "ShiftLeft yerdeyken yuvarlanmayı başlatmalı"
        );
        assert!(
            (roll.travelled() - ROLL_DISTANCE).abs() <= ROLL_DISTANCE_TOLERANCE,
            "Yuvarlanma {} px (± {:.2}) gitmeli, çıkan {:.2} px ({:.2} tile)",
            ROLL_DISTANCE,
            ROLL_DISTANCE_TOLERANCE,
            roll.travelled(),
            roll.travelled() / TILE
        );
        // Tuş basılı değilken roll bitince oyuncu durur: toplam yol = roll yolu.
        assert!(
            (roll.last().x - roll.travelled()).abs() < 0.01,
            "Roll bitince oyuncu olduğu yerde durmalı: roll sonu x = {:.2}, son x = {:.2}",
            roll.travelled(),
            roll.last().x
        );
    }

    #[test]
    fn test_roll_forces_roll_speed_every_step() {
        // Yön tuşu yok: player_input her adım velocity.x'i sıfırlar, roll her adım geri yazmalı.
        let roll = roll_on_flat_ground(&[], 1.0);
        let mut prev_x = roll.start_x;
        for (i, s) in roll.samples.iter().enumerate() {
            if s.rolling {
                assert!(
                    (s.x - prev_x - ROLL_STEP).abs() < 1e-3,
                    "Adım {}: yuvarlanırken adım başı {:.3} px gidilmeli, çıkan {:.3} px",
                    i,
                    ROLL_STEP,
                    s.x - prev_x
                );
            }
            prev_x = s.x;
        }
    }

    #[test]
    fn test_roll_flat_ground_duration_is_about_roll_time() {
        let roll = roll_on_flat_ground(&[], 1.0);

        assert!(
            (roll.duration() - ROLL_TIME).abs() <= ROLL_TIME_TOLERANCE,
            "Yuvarlanma {} sn (± {:.4}) sürmeli, çıkan {:.4} sn ({} adım)",
            ROLL_TIME,
            ROLL_TIME_TOLERANCE,
            roll.duration(),
            roll.rolling_steps()
        );
        assert!(
            !roll.last().rolling,
            "60 adım sonra yuvarlanma bitmiş olmalı"
        );
    }

    #[test]
    fn test_roll_shrinks_hitbox_and_restores_it_exactly() {
        let roll = roll_on_flat_ground(&[], 1.0);

        for (i, s) in roll.samples.iter().enumerate() {
            let expected = if s.rolling { R } else { H };
            assert_eq!(
                s.half, expected,
                "Adım {} (yuvarlanıyor: {}): half_size {:?} olmalı, çıkan {:?}",
                i, s.rolling, expected, s.half
            );
        }
        assert_eq!(
            roll.last().half,
            PLAYER_HALF_SIZE,
            "Roll bitince kutu tam eski boyutuna dönmeli"
        );
    }

    #[test]
    fn test_roll_feet_stay_on_floor_on_flat_ground() {
        let roll = roll_on_flat_ground(&[], 1.0);

        for (i, s) in roll.samples.iter().enumerate() {
            assert!(
                (s.feet - FLOOR_TOP).abs() < 0.05,
                "Adım {} (yuvarlanıyor: {}): ayaklar zeminde (y = {}) kalmalı, çıkan {:.3}",
                i,
                s.rolling,
                FLOOR_TOP,
                s.feet
            );
            assert!(
                s.grounded,
                "Adım {} (yuvarlanıyor: {}): düz zeminde oyuncu yerden kesilmemeli",
                i, s.rolling
            );
        }
    }

    #[test]
    fn test_roll_start_step_shrinks_hitbox_keeps_feet_and_clears_buffer() {
        let mut app = roll_only_app();
        let feet = 100.0;
        let player = app
            .world_mut()
            .spawn((
                Player {
                    is_grounded: true,
                    roll_buffer: ROLL_BUFFER_TIME,
                    ..default()
                },
                Transform::from_xyz(7.0, feet + H.y, 0.0),
            ))
            .id();
        app.update();

        let pos = app.world().get::<Transform>(player).unwrap().translation;
        let state = app.world().get::<Player>(player).unwrap();
        let roll = state
            .roll
            .expect("Yerde, bekleyen istekle yuvarlanma başlamalı");
        assert_eq!(
            roll.dir, 1.0,
            "Yön tuşu yokken yön facing (+1) olmalı, çıkan {}",
            roll.dir
        );
        assert_eq!(
            roll.stand_half_size, H,
            "Ayaktaki kutu saklanmalı: beklenen {:?}, çıkan {:?}",
            H, roll.stand_half_size
        );
        assert_eq!(
            state.half_size, R,
            "Kutu ROLL_HALF_SIZE'a küçülmeli: beklenen {:?}, çıkan {:?}",
            R, state.half_size
        );
        assert!(
            (pos.y - (feet + R.y)).abs() < 1e-3,
            "Merkez aşağı inmeli ki ayaklar y = {} kalsın: beklenen merkez {}, çıkan {}",
            feet,
            feet + R.y,
            pos.y
        );
        assert_eq!(
            pos.x, 7.0,
            "player_roll x konumuna dokunmamalı (onu fizik taşır), çıkan {}",
            pos.x
        );
        assert_eq!(
            state.roll_buffer, 0.0,
            "Başlayınca istek temizlenmeli, kalan {}",
            state.roll_buffer
        );
        assert!(
            (state.velocity.x - ROLL_SPEED).abs() < 1e-3,
            "Başladığı adımda da hız roll hızı olmalı: beklenen {}, çıkan {}",
            ROLL_SPEED,
            state.velocity.x
        );
    }

    #[test]
    fn test_roll_start_step_lowers_center_by_the_players_own_height_difference() {
        // Ayaktaki kutu bilerek PLAYER_HALF_SIZE'dan farklı: fark sabitten değil, oyuncunun kutusundan hesaplanmalı.
        let stand = Vec2::new(10.0, 24.0);
        let mut app = roll_only_app();
        let feet = 100.0;
        let player = app
            .world_mut()
            .spawn((
                Player {
                    is_grounded: true,
                    roll_buffer: ROLL_BUFFER_TIME,
                    half_size: stand,
                    ..default()
                },
                Transform::from_xyz(0.0, feet + stand.y, 0.0),
            ))
            .id();
        app.update();

        let pos = app.world().get::<Transform>(player).unwrap().translation;
        let state = app.world().get::<Player>(player).unwrap();
        let roll = state.roll.expect("Yuvarlanma başlamalı");
        assert_eq!(
            roll.stand_half_size, stand,
            "Oyuncunun kendi kutusu saklanmalı: beklenen {:?}, çıkan {:?}",
            stand, roll.stand_half_size
        );
        assert!(
            (pos.y - (feet + R.y)).abs() < 1e-3,
            "Merkez {} px inmeli ki ayaklar y = {} kalsın: beklenen merkez {}, çıkan {}",
            stand.y - R.y,
            feet,
            feet + R.y,
            pos.y
        );
    }

    // Süresi dolmak üzere olan, ayakları y = 100'de yuvarlanan oyuncu (ayaktaki kutusu `stand`).
    fn spawn_ending_roller(app: &mut App, stand: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                Player {
                    is_grounded: true,
                    half_size: R,
                    roll: Some(Roll {
                        dir: -1.0,
                        elapsed: ROLL_TIME,
                        stand_half_size: stand,
                    }),
                    ..default()
                },
                Transform::from_xyz(0.0, 100.0 + R.y, 0.0),
            ))
            .id()
    }

    #[test]
    fn test_roll_end_step_restores_stored_hitbox_keeps_feet_and_sets_cooldown() {
        // Saklanan kutu bilerek PLAYER_HALF_SIZE'dan farklı: sabit değil, saklanan kullanılmalı.
        let stand = Vec2::new(10.0, 24.0);
        let mut app = roll_only_app();
        let player = spawn_ending_roller(&mut app, stand);
        app.update();

        let pos = app.world().get::<Transform>(player).unwrap().translation;
        let state = app.world().get::<Player>(player).unwrap();
        assert!(
            state.roll.is_none(),
            "Süre dolunca ve yer varken yuvarlanma bitmeli"
        );
        assert_eq!(
            state.half_size, stand,
            "Saklanan kutuya dönülmeli: beklenen {:?}, çıkan {:?}",
            stand, state.half_size
        );
        assert!(
            (pos.y - (100.0 + stand.y)).abs() < 1e-3,
            "Merkez yukarı çıkmalı ki ayaklar y = 100 kalsın: beklenen merkez {}, çıkan {}",
            100.0 + stand.y,
            pos.y
        );
        assert!(
            (state.roll_cooldown - ROLL_COOLDOWN).abs() < 1e-6,
            "Ayağa kalkınca bekleme süresi başlamalı: beklenen {}, çıkan {}",
            ROLL_COOLDOWN,
            state.roll_cooldown
        );
    }

    #[test]
    fn test_roll_end_step_keeps_rolling_when_blocked_above() {
        // Ayakların 2 tile üstünde tavan: duvar engeller, platform engellemez.
        let ceiling_y = 100.0 + 2.0 * TILE + TILE / 2.0;
        let cases: [(&str, bool, &dyn Fn(&mut App, f32, f32)); 2] = [
            ("duvar", true, &spawn_wall),
            ("platform", false, &spawn_platform),
        ];
        for (name, blocks, spawn_tile) in cases {
            let mut app = roll_only_app();
            spawn_tile(&mut app, 0.0, ceiling_y);
            let player = spawn_ending_roller(&mut app, H);
            app.update();

            let pos = app.world().get::<Transform>(player).unwrap().translation;
            let state = app.world().get::<Player>(player).unwrap();
            if blocks {
                assert!(
                    state.roll.is_some(),
                    "Tavan ({}) varken ayağa kalkılmamalı",
                    name
                );
                assert_eq!(
                    state.half_size, R,
                    "Tavan ({}) altında kutu küçük kalmalı, çıkan {:?}",
                    name, state.half_size
                );
                assert!(
                    (pos.y - (100.0 + R.y)).abs() < 1e-3,
                    "Tavan ({}) altında merkez yerinde kalmalı, çıkan {}",
                    name,
                    pos.y
                );
                assert!(
                    (state.velocity.x - (-ROLL_SPEED)).abs() < 1e-3,
                    "Tavan ({}) altında roll hızı sürmeli: beklenen {}, çıkan {}",
                    name,
                    -ROLL_SPEED,
                    state.velocity.x
                );
                assert!(
                    state.roll_cooldown <= 0.0,
                    "Tavan ({}) altında bekleme süresi başlamamalı, çıkan {}",
                    name,
                    state.roll_cooldown
                );
            } else {
                assert!(
                    state.roll.is_none(),
                    "Üstteki karo ({}) ayağa kalkmayı engellememeli",
                    name
                );
                assert_eq!(
                    state.half_size, H,
                    "Üstteki karo ({}) varken de kutu geri dönmeli, çıkan {:?}",
                    name, state.half_size
                );
            }
        }
    }

    #[test]
    fn test_roll_restores_a_custom_standing_hitbox() {
        let stand = Vec2::new(10.0, 24.0);
        let mut app = roll_app();
        spawn_floor(&mut app, -20, 20, 0.0);
        let player = app
            .world_mut()
            .spawn((
                Player {
                    is_grounded: true,
                    half_size: stand,
                    ..default()
                },
                Transform::from_xyz(0.0, FLOOR_TOP + stand.y, 0.0),
                GlobalTransform::default(),
            ))
            .id();
        press(&mut app, KeyCode::ShiftLeft);
        let samples = roll_run(&mut app, player, 60);

        assert!(samples.iter().any(|s| s.rolling), "Yuvarlanma başlamalı");
        for (i, s) in samples.iter().enumerate() {
            let expected = if s.rolling { R } else { stand };
            assert_eq!(
                s.half, expected,
                "Adım {}: half_size {:?} olmalı, çıkan {:?}",
                i, expected, s.half
            );
            assert!(
                (s.feet - FLOOR_TOP).abs() < 0.05,
                "Adım {}: ayaklar zeminde (y = {}) kalmalı, çıkan {:.3}",
                i,
                FLOOR_TOP,
                s.feet
            );
        }
    }

    #[test]
    fn test_roll_cooldown_blocks_restart_then_expires() {
        let mut app = roll_app();
        spawn_floor(&mut app, -40, 40, 0.0);
        let player = spawn_roller(&mut app, 0.0);
        press(&mut app, KeyCode::ShiftLeft);

        // İlk roll bitene kadar koş.
        let mut ended = None;
        let mut was_rolling = false;
        for _ in 0..60 {
            let s = roll_step(&mut app, player);
            if was_rolling && !s.rolling {
                ended = Some(s);
                break;
            }
            was_rolling = s.rolling;
        }
        let ended = ended.expect("İlk yuvarlanma 60 adımda başlayıp bitmeli");
        assert!(
            (ended.cooldown - ROLL_COOLDOWN).abs() < 1e-6,
            "Roll bittiği adımda bekleme süresi {} olmalı, çıkan {}",
            ROLL_COOLDOWN,
            ended.cooldown
        );

        // Bekleme sürerken yeniden bas: başlamamalı. İstek (0.1 sn) bekleme süresinden (0.3 sn) önce ölür.
        release(&mut app, KeyCode::ShiftLeft);
        press(&mut app, KeyCode::ShiftLeft);
        let waiting = roll_run(&mut app, player, 40);
        assert!(
            waiting.iter().all(|s| !s.rolling),
            "Bekleme süresinde basılan roll başlamamalı; süresi dolan istek sonradan da çalışmamalı"
        );
        let cooled_steps = waiting
            .iter()
            .position(|s| s.cooldown <= 0.0)
            .map(|i| i + 1);
        let cooled_time = cooled_steps.map_or(f32::INFINITY, |n| n as f32 * FIXED_DT);
        assert!(
            (cooled_time - ROLL_COOLDOWN).abs() <= ROLL_TIME_TOLERANCE,
            "Bekleme süresi {} sn'de bitmeli, çıkan {} sn",
            ROLL_COOLDOWN,
            cooled_time
        );

        // Bekleme bitti: yeni basış yuvarlanmayı başlatmalı.
        release(&mut app, KeyCode::ShiftLeft);
        press(&mut app, KeyCode::ShiftLeft);
        let again = roll_step(&mut app, player);
        assert!(
            again.rolling,
            "Bekleme süresi bitince yeniden yuvarlanılabilmeli (kalan bekleme {})",
            again.cooldown
        );
    }

    #[test]
    fn test_roll_cannot_start_in_air() {
        let mut app = roll_app();
        spawn_floor(&mut app, -20, 20, 0.0);
        let player = app
            .world_mut()
            .spawn((
                Player::default(),
                Transform::from_xyz(0.0, FLOOR_TOP + 6.0 * TILE + H.y, 0.0),
                GlobalTransform::default(),
            ))
            .id();
        press(&mut app, KeyCode::ShiftLeft);
        let samples = roll_run(&mut app, player, 120);

        assert!(
            samples.iter().all(|s| !s.rolling),
            "Havadayken yuvarlanma başlamamalı (istek inişten önce ölür)"
        );
        assert!(
            samples.iter().all(|s| s.half == H),
            "Havada basılan roll kutuyu küçültmemeli"
        );
        let last = samples.last().unwrap();
        assert!(
            last.grounded && (last.feet - FLOOR_TOP).abs() < 0.05,
            "Oyuncu normal şekilde yere inmeli, ayak y = {}",
            last.feet
        );
    }

    #[test]
    fn test_roll_buffered_press_starts_on_landing() {
        let mut app = roll_app();
        spawn_floor(&mut app, -20, 20, 0.0);
        // Ayaklar zeminin 2 px üstünde: iniş 3 adım sürer, istek 6 adım yaşar.
        let player = app
            .world_mut()
            .spawn((
                Player::default(),
                Transform::from_xyz(0.0, FLOOR_TOP + 2.0 + H.y, 0.0),
                GlobalTransform::default(),
            ))
            .id();
        press(&mut app, KeyCode::ShiftLeft);
        let samples = roll_run(&mut app, player, 30);

        let first = samples
            .iter()
            .position(|s| s.rolling)
            .expect("İnişten hemen önce basılan roll inince başlamalı");
        assert!(first >= 1, "Yuvarlanma havadayken (ilk adımda) başlamamalı");
        assert!(
            samples[first - 1].grounded,
            "Yuvarlanma ancak oyuncu yere değdikten sonra başlamalı (adım {})",
            first
        );
        assert!(
            (samples[first].feet - FLOOR_TOP).abs() < 0.05,
            "Yuvarlanma başladığında ayaklar zeminde olmalı, çıkan {:.3}",
            samples[first].feet
        );
    }

    #[test]
    fn test_roll_buffer_expires() {
        let mut app = roll_only_app();
        let player = app
            .world_mut()
            .spawn((
                Player {
                    roll_buffer: ROLL_BUFFER_TIME,
                    ..default()
                }, // havada
                Transform::from_xyz(0.0, 500.0, 0.0),
            ))
            .id();

        // 0.1 sn = 6.4 adım: 7. adımda istek ölmüş olmalı.
        for _ in 0..7 {
            app.update();
        }
        let buffer = app.world().get::<Player>(player).unwrap().roll_buffer;
        assert!(
            buffer <= 0.0,
            "İstek {} sn sonra bitmiş olmalı, kalan {}",
            ROLL_BUFFER_TIME,
            buffer
        );

        app.world_mut()
            .get_mut::<Player>(player)
            .unwrap()
            .is_grounded = true;
        app.update();
        assert!(
            app.world().get::<Player>(player).unwrap().roll.is_none(),
            "Süresi dolmuş istek yuvarlanma başlatmamalı"
        );
    }

    #[test]
    fn test_roll_start_conditions() {
        // (ad, hazırlık, başlamalı mı)
        let climb = LedgeClimb {
            from: Vec2::ZERO,
            to: Vec2::new(10.0, 40.0),
            elapsed: 0.0,
        };
        let cases: [(&str, Player, bool); 6] = [
            (
                "yerde + istek",
                Player {
                    is_grounded: true,
                    roll_buffer: ROLL_BUFFER_TIME,
                    ..default()
                },
                true,
            ),
            (
                "istek yok",
                Player {
                    is_grounded: true,
                    ..default()
                },
                false,
            ),
            (
                "havada",
                Player {
                    is_grounded: false,
                    roll_buffer: ROLL_BUFFER_TIME,
                    ..default()
                },
                false,
            ),
            (
                "bekleme süresinde",
                Player {
                    is_grounded: true,
                    roll_buffer: ROLL_BUFFER_TIME,
                    roll_cooldown: 0.2,
                    ..default()
                },
                false,
            ),
            (
                "kenara tırmanırken",
                Player {
                    is_grounded: true,
                    roll_buffer: ROLL_BUFFER_TIME,
                    ledge_climb: Some(climb),
                    ..default()
                },
                false,
            ),
            // Bekleme süresi bu adımda bitiyor: aynı adımda başlayabilir.
            (
                "bekleme az önce bitti",
                Player {
                    is_grounded: true,
                    roll_buffer: ROLL_BUFFER_TIME,
                    roll_cooldown: FIXED_DT / 2.0,
                    ..default()
                },
                true,
            ),
        ];
        for (name, state, should_start) in cases {
            let mut app = roll_only_app();
            let y = 100.0 + state.half_size.y;
            let player = app
                .world_mut()
                .spawn((state, Transform::from_xyz(0.0, y, 0.0)))
                .id();
            app.update();

            let pos = app.world().get::<Transform>(player).unwrap().translation;
            let state = app.world().get::<Player>(player).unwrap();
            assert_eq!(
                state.roll.is_some(),
                should_start,
                "Durum '{}': yuvarlanma başlamalı mı = {}",
                name,
                should_start
            );
            if !should_start {
                assert_eq!(
                    state.half_size, H,
                    "Durum '{}': başlamayan roll kutuya dokunmamalı, çıkan {:?}",
                    name, state.half_size
                );
                assert_eq!(
                    pos.y, y,
                    "Durum '{}': başlamayan roll konuma dokunmamalı, çıkan {}",
                    name, pos.y
                );
            }
        }
    }

    #[test]
    fn test_roll_direction_uses_move_dir_else_facing() {
        // (basılı tuşlar, facing, beklenen yön)
        let cases: [(&[KeyCode], f32, f32); 5] = [
            (&[], 1.0, 1.0),
            (&[], -1.0, -1.0),
            (&[KeyCode::KeyD], 1.0, 1.0),
            (&[KeyCode::KeyA], 1.0, -1.0), // basılı tuş, eski bakış yönünü ezer
            (&[KeyCode::KeyD], -1.0, 1.0),
        ];
        for (held, facing, dir) in cases {
            let roll = roll_on_flat_ground(held, facing);
            assert!(
                roll.rolling_steps() > 0,
                "Tuşlar {:?}, facing {}: yuvarlanma başlamalı",
                held,
                facing
            );
            assert!(
                (roll.travelled() - dir * ROLL_DISTANCE).abs() <= ROLL_DISTANCE_TOLERANCE,
                "Tuşlar {:?}, facing {}: {} px gidilmeli, çıkan {:.2} px",
                held,
                facing,
                dir * ROLL_DISTANCE,
                roll.travelled()
            );
        }
    }

    #[test]
    fn test_roll_start_step_picks_direction() {
        // (move_dir, facing, beklenen yön)
        for (move_dir, facing, dir) in [
            (0.0, 1.0, 1.0),
            (0.0, -1.0, -1.0),
            (-1.0, 1.0, -1.0),
            (1.0, -1.0, 1.0),
        ] {
            let mut app = roll_only_app();
            let player = app
                .world_mut()
                .spawn((
                    Player {
                        is_grounded: true,
                        roll_buffer: ROLL_BUFFER_TIME,
                        move_dir,
                        facing,
                        ..default()
                    },
                    Transform::from_xyz(0.0, 100.0 + H.y, 0.0),
                ))
                .id();
            app.update();

            let state = app.world().get::<Player>(player).unwrap();
            let roll = state.roll.expect("Yuvarlanma başlamalı");
            assert_eq!(
                roll.dir, dir,
                "move_dir {}, facing {}: yön {} olmalı, çıkan {}",
                move_dir, facing, dir, roll.dir
            );
            assert!(
                (state.velocity.x - dir * ROLL_SPEED).abs() < 1e-3,
                "move_dir {}, facing {}: hız {} olmalı, çıkan {}",
                move_dir,
                facing,
                dir * ROLL_SPEED,
                state.velocity.x
            );
        }
    }

    #[test]
    fn test_roll_left_mirrors_right() {
        let right = roll_on_flat_ground(&[], 1.0);
        let left = roll_on_flat_ground(&[], -1.0);

        assert!(
            left.travelled() < 0.0,
            "Sola yuvarlanma x'i azaltmalı, çıkan {:.2} px",
            left.travelled()
        );
        assert!(
            (left.travelled() + right.travelled()).abs() < 0.01,
            "Sol ve sağ yuvarlanma aynı yolu gitmeli: sağ {:.3} px, sol {:.3} px",
            right.travelled(),
            left.travelled()
        );
        assert_eq!(
            left.rolling_steps(),
            right.rolling_steps(),
            "Sol ve sağ yuvarlanma aynı sürmeli"
        );
        assert_eq!(
            left.last().half,
            H,
            "Sola yuvarlanınca da kutu geri dönmeli"
        );
        assert!(
            (left.last().feet - FLOOR_TOP).abs() < 0.05,
            "Sola yuvarlanınca da ayaklar zeminde kalmalı, çıkan {}",
            left.last().feet
        );
    }

    #[test]
    fn test_roll_cancel_reverse_input_stops_roll_and_walks_back() {
        for (roll_key, reverse_key, dir) in [
            (KeyCode::KeyD, KeyCode::KeyA, 1.0),
            (KeyCode::KeyA, KeyCode::KeyD, -1.0),
        ] {
            let mut app = roll_app();
            spawn_floor(&mut app, -20, 20, 0.0);
            let player = spawn_roller(&mut app, 0.0);
            press(&mut app, roll_key);
            press(&mut app, KeyCode::ShiftLeft);
            let before = *roll_run(&mut app, player, 5).last().unwrap();
            assert!(
                before.rolling,
                "Kontrol ({:?}): 5 adım sonra oyuncu hâlâ yuvarlanıyor olmalı",
                roll_key
            );

            // Ters yöne bas: aynı adımda roll biter ve oyuncu ters yöne yürür.
            release(&mut app, roll_key);
            press(&mut app, reverse_key);
            let s = roll_step(&mut app, player);
            let walk_step = Player::default().speed * FIXED_DT;

            assert!(
                !s.rolling,
                "{:?} yönünde yuvarlanırken {:?} basılınca roll aynı adımda bozulmalı",
                roll_key, reverse_key
            );
            assert_eq!(
                s.half, H,
                "Bozulan roll ayaktaki kutuyu geri vermeli, çıkan {:?}",
                s.half
            );
            assert!(
                (s.feet - FLOOR_TOP).abs() < 0.05,
                "Bozulan roll'da ayaklar zeminde kalmalı, ayak y = {:.3}",
                s.feet
            );
            assert!(
                (s.x - before.x + dir * walk_step).abs() < 1e-3,
                "Roll bozulduğu adımda oyuncu ters yöne yürümeli: beklenen {:.3} px, çıkan {:.3} px",
                -dir * walk_step,
                s.x - before.x
            );
            assert!(
                (s.cooldown - ROLL_COOLDOWN).abs() < 1e-6,
                "Bozulan roll da bekleme süresini başlatmalı: beklenen {}, çıkan {}",
                ROLL_COOLDOWN,
                s.cooldown
            );
        }
    }

    #[test]
    fn test_roll_cancel_same_direction_or_no_input_does_not_cancel() {
        let plain = roll_on_flat_ground(&[], 1.0);
        let held = roll_on_flat_ground(&[KeyCode::KeyD], 1.0);

        assert!(
            (plain.duration() - ROLL_TIME).abs() <= ROLL_TIME_TOLERANCE,
            "Tuş basılı değilken roll tam süresini doldurmalı: beklenen {} sn, çıkan {:.4} sn",
            ROLL_TIME,
            plain.duration()
        );
        assert_eq!(
            held.rolling_steps(),
            plain.rolling_steps(),
            "Roll yönündeki tuş roll'u bozmamalı: beklenen {} adım, çıkan {}",
            plain.rolling_steps(),
            held.rolling_steps()
        );
    }

    #[test]
    fn test_roll_cancel_is_ignored_when_there_is_no_room_to_stand() {
        // Alçak tünelin içinde ayağa kalkılamaz: ters tuş da zıplama da roll'u bozmaz,
        // süre dolmadan yön kilitli kalır.
        for key in [KeyCode::KeyA, KeyCode::Space] {
            let tunnel_left = 40.0;
            let mut app = roll_app();
            spawn_floor(&mut app, -20, 40, 0.0);
            spawn_low_ceiling(&mut app, tunnel_left, 12);
            let player = spawn_roller(&mut app, tunnel_left - H.x - 2.0);
            press(&mut app, KeyCode::ShiftLeft);
            let mut prev = *roll_run(&mut app, player, 8).last().unwrap();

            press(&mut app, key);
            for i in 0..8 {
                let s = roll_step(&mut app, player);
                assert!(
                    s.rolling,
                    "{:?}, adım {}: tavan alçakken roll bozulmamalı",
                    key, i
                );
                assert!(
                    (s.x - prev.x - ROLL_STEP).abs() < 1e-3,
                    "{:?}, adım {}: roll aynı yönde ve hızda sürmeli: beklenen {:.3} px, çıkan {:.3} px",
                    key,
                    i,
                    ROLL_STEP,
                    s.x - prev.x
                );
                assert!(
                    (s.feet - FLOOR_TOP).abs() < 0.05,
                    "{:?}, adım {}: ayaklar zeminde kalmalı, ayak y = {:.3}",
                    key,
                    i,
                    s.feet
                );
                prev = s;
            }
        }
    }

    #[test]
    fn test_roll_pressing_roll_again_mid_roll_changes_nothing() {
        let plain = roll_on_flat_ground(&[], 1.0);

        let mut app = roll_app();
        spawn_floor(&mut app, -20, 20, 0.0);
        let player = spawn_roller(&mut app, 0.0);
        press(&mut app, KeyCode::ShiftLeft);
        let mut samples = Vec::new();
        for i in 0..60 {
            if i == 5 {
                release(&mut app, KeyCode::ShiftLeft);
                press(&mut app, KeyCode::ShiftLeft);
            }
            samples.push(roll_step(&mut app, player));
        }
        let pressed = FlatRoll {
            start_x: 0.0,
            samples,
        };

        assert_eq!(
            pressed.rolling_steps(),
            plain.rolling_steps(),
            "Yuvarlanırken tekrar basmak süreyi değiştirmemeli: beklenen {} adım, çıkan {}",
            plain.rolling_steps(),
            pressed.rolling_steps()
        );
        assert!(
            (pressed.travelled() - plain.travelled()).abs() < 0.01,
            "Yuvarlanırken tekrar basmak yolu değiştirmemeli: beklenen {:.2} px, çıkan {:.2} px",
            plain.travelled(),
            pressed.travelled()
        );
        for (i, s) in pressed.samples.iter().enumerate() {
            assert!(
                (s.feet - FLOOR_TOP).abs() < 0.05,
                "Adım {}: yuvarlanırken yeniden roll ayakları zeminden ayırmamalı, ayak y = {:.3}",
                i,
                s.feet
            );
            let expected = if s.rolling { R } else { H };
            assert_eq!(
                s.half, expected,
                "Adım {}: half_size {:?} olmalı, çıkan {:?}",
                i, expected, s.half
            );
        }
    }

    #[test]
    fn test_roll_passes_under_two_tile_gap_that_blocks_walking() {
        // Alçak tavan x = 40..72, altında 2 tile boşluk. Oyuncunun ön yüzü tavana 2 px.
        let gap_left = 40.0;
        let gap_right = gap_left + 2.0 * TILE;
        let start_x = gap_left - H.x - 2.0;

        let mut walk = roll_app();
        spawn_floor(&mut walk, -20, 20, 0.0);
        spawn_low_ceiling(&mut walk, gap_left, 2);
        let walker = spawn_roller(&mut walk, start_x);
        press(&mut walk, KeyCode::KeyD);
        let walked = *roll_run(&mut walk, walker, 200).last().unwrap();
        assert!(
            walked.x + H.x <= gap_left + 0.01,
            "Yürüyen (3.8 tile) oyuncu 2 tile'lık boşluğa girememeli: ön yüz x = {:.2}, tavan x = {}",
            walked.x + H.x,
            gap_left
        );

        let mut roll = roll_app();
        spawn_floor(&mut roll, -20, 20, 0.0);
        spawn_low_ceiling(&mut roll, gap_left, 2);
        let roller = spawn_roller(&mut roll, start_x);
        press(&mut roll, KeyCode::ShiftLeft);
        let samples = roll_run(&mut roll, roller, 120);
        let last = samples.last().unwrap();

        assert!(
            last.x - H.x >= gap_right - 0.2,
            "Yuvarlanan oyuncu boşluğun öbür tarafına geçmeli: arka yüz x = {:.2}, tavanın sonu x = {}",
            last.x - H.x,
            gap_right
        );
        assert!(!last.rolling, "Öbür tarafta yuvarlanma bitmiş olmalı");
        assert_eq!(
            last.half, H,
            "Öbür tarafta kutu geri dönmeli, çıkan {:?}",
            last.half
        );
        assert!(
            last.grounded && (last.feet - FLOOR_TOP).abs() < 0.05,
            "Öbür tarafta oyuncu zeminde durmalı, ayak y = {:.3}",
            last.feet
        );
    }

    #[test]
    fn test_roll_is_extended_through_a_long_low_tunnel() {
        // 8 tile'lık (128 px) tünel: 5 tile'lık roll içeride biter, çıkışa kadar uzamalı.
        let tunnel_left = 40.0;
        let tunnel_right = tunnel_left + 8.0 * TILE;
        let mut app = roll_app();
        spawn_floor(&mut app, -20, 40, 0.0);
        spawn_low_ceiling(&mut app, tunnel_left, 8);
        let player = spawn_roller(&mut app, tunnel_left - H.x - 2.0);
        press(&mut app, KeyCode::ShiftLeft);
        let samples = roll_run(&mut app, player, 200);

        let mut inside = 0;
        let mut prev_x = tunnel_left - H.x - 2.0;
        for (i, s) in samples.iter().enumerate() {
            // Ayaktaki kutu bu x'te tavanla çakışır mıydı?
            let under_ceiling = s.x + H.x > tunnel_left + 0.2 && s.x - H.x < tunnel_right - 0.2;
            if under_ceiling {
                inside += 1;
                assert!(
                    s.rolling,
                    "Adım {}: tünelin içinde (x = {:.2}) ayağa kalkılmamalı",
                    i, s.x
                );
                assert_eq!(
                    s.half, R,
                    "Adım {}: tünelin içinde kutu küçük kalmalı, çıkan {:?}",
                    i, s.half
                );
                assert!(
                    (s.x - prev_x - ROLL_STEP).abs() < 1e-3,
                    "Adım {}: uzayan roll hızını korumalı: beklenen {:.3} px, çıkan {:.3} px",
                    i,
                    ROLL_STEP,
                    s.x - prev_x
                );
            }
            assert!(
                (s.feet - FLOOR_TOP).abs() < 0.05,
                "Adım {}: ayaklar zeminde kalmalı, çıkan {:.3}",
                i,
                s.feet
            );
            prev_x = s.x;
        }
        let rolling_time = samples.iter().filter(|s| s.rolling).count() as f32 * FIXED_DT;
        let last = samples.last().unwrap();

        assert!(
            inside > 30,
            "Oyuncu tünele girmiş olmalı, içeride geçen adım = {}",
            inside
        );
        assert!(
            rolling_time > ROLL_TIME + 0.2,
            "Tünelde roll uzamalı: {} sn'den belirgin uzun sürmeli, çıkan {:.3} sn",
            ROLL_TIME,
            rolling_time
        );
        assert!(!last.rolling, "Tünelden çıkınca yuvarlanma bitmeli");
        assert_eq!(
            last.half, H,
            "Tünelden çıkınca kutu geri dönmeli, çıkan {:?}",
            last.half
        );
        assert!(
            last.x - H.x >= tunnel_right - 0.2,
            "Oyuncu tünelin dışında ayağa kalkmalı: arka yüz x = {:.2}, tünel sonu x = {}",
            last.x - H.x,
            tunnel_right
        );
        assert!(
            last.x - H.x <= tunnel_right + ROLL_STEP + 0.2,
            "Oyuncu yer bulduğu ilk adımda ayağa kalkmalı: arka yüz x = {:.2}, tünel sonu x = {}",
            last.x - H.x,
            tunnel_right
        );
    }

    #[test]
    fn test_roll_wall_stops_motion_but_roll_ends_on_time() {
        // 6 tile'lık duvar, sol yüzü x = 40. Oyuncu x = 0'dan sağa yuvarlanır: 27.2 px sonra dayanır.
        let wall_left = 40.0;
        let mut app = roll_app();
        spawn_floor(&mut app, -20, 20, 0.0);
        for row in 1..=6 {
            spawn_wall(&mut app, wall_left + TILE / 2.0, row as f32 * TILE);
        }
        let player = spawn_roller(&mut app, 0.0);
        press(&mut app, KeyCode::ShiftLeft);
        let samples = roll_run(&mut app, player, 60);
        let flat = roll_on_flat_ground(&[], 1.0);

        for (i, s) in samples.iter().enumerate() {
            assert!(
                s.x + s.half.x <= wall_left + 0.01,
                "Adım {}: oyuncu duvarın içine girmemeli, ön yüz x = {:.3}",
                i,
                s.x + s.half.x
            );
            assert!(
                (s.feet - FLOOR_TOP).abs() < 0.05,
                "Adım {}: ayaklar zeminde kalmalı, çıkan {:.3}",
                i,
                s.feet
            );
        }
        // 0.25 sn: duvara çoktan dayandı ama süre dolmadı, hâlâ yuvarlanıyor olmalı.
        assert!(
            samples[15].x + R.x > wall_left - 0.1,
            "Adım 15'te oyuncu duvara dayanmış olmalı, ön yüz x = {:.2}",
            samples[15].x + R.x
        );
        assert!(
            samples[15].rolling,
            "Duvara çarpmak yuvarlanmayı erken bitirmemeli"
        );

        let rolling_steps = samples.iter().filter(|s| s.rolling).count();
        assert_eq!(
            rolling_steps,
            flat.rolling_steps(),
            "Duvara dayanan roll da aynı sürede bitmeli: beklenen {} adım, çıkan {}",
            flat.rolling_steps(),
            rolling_steps
        );
        let last = samples.last().unwrap();
        assert!(!last.rolling, "Süre dolunca yuvarlanma bitmeli");
        assert_eq!(
            last.half, H,
            "Duvarın dibinde kutu geri dönmeli, çıkan {:?}",
            last.half
        );
        assert!(last.grounded, "Duvarın dibinde oyuncu yerde olmalı");
    }

    #[test]
    fn test_roll_off_a_ledge_falls_and_ends_standing() {
        // Üst zeminin sağ kenarı x = 40; alt zemin 4 tile aşağıda.
        let lower_top = FLOOR_TOP - 4.0 * TILE;
        let mut app = roll_app();
        spawn_floor(&mut app, -8, 2, 0.0);
        spawn_floor(&mut app, 0, 30, -4.0 * TILE);
        let player = spawn_roller(&mut app, 10.0);
        press(&mut app, KeyCode::ShiftLeft);
        let samples = roll_run(&mut app, player, 120);

        let airborne_rolling = samples
            .iter()
            .filter(|s| s.rolling && !s.grounded && s.feet < FLOOR_TOP - 0.5)
            .count();
        assert!(
            airborne_rolling >= 3,
            "Kenardan çıkınca roll havada sürmeli ve yerçekimi çalışmalı, havada yuvarlanan adım = {}",
            airborne_rolling
        );
        for (i, s) in samples.iter().enumerate() {
            let expected = if s.rolling { R } else { H };
            assert_eq!(
                s.half, expected,
                "Adım {}: half_size {:?} olmalı, çıkan {:?}",
                i, expected, s.half
            );
        }
        let rolling_steps = samples.iter().filter(|s| s.rolling).count();
        assert!(
            (rolling_steps as f32 * FIXED_DT - ROLL_TIME).abs() <= ROLL_TIME_TOLERANCE,
            "Havada da roll {} sn sürmeli, çıkan {:.4} sn",
            ROLL_TIME,
            rolling_steps as f32 * FIXED_DT
        );

        let last = samples.last().unwrap();
        assert!(!last.rolling, "Yuvarlanma bitmiş olmalı");
        assert!(
            last.x - H.x > 40.0,
            "Oyuncu kenarın ötesine geçmiş olmalı, x = {:.2}",
            last.x
        );
        assert!(last.grounded, "Oyuncu alt zemine inmiş olmalı");
        assert!(
            (last.feet - lower_top).abs() < 0.05,
            "Oyuncu alt zeminde ayakta durmalı: beklenen ayak y = {}, çıkan {:.3}",
            lower_top,
            last.feet
        );
    }

    #[test]
    fn test_roll_no_ledge_grab_while_rolling() {
        // 6 tile'lık bloğun yanında, ayakları zeminden 4.5 tile yukarıda düşen oyuncu, bloğa doğru basıyor.
        let run = |rolling: bool| {
            let mut app = ledge_app();
            spawn_block(&mut app, 6, spawn_wall);
            let half = if rolling { R } else { H };
            let player = app
                .world_mut()
                .spawn((
                    Player {
                        move_dir: 1.0,
                        half_size: half,
                        roll: rolling.then_some(Roll {
                            dir: 1.0,
                            elapsed: 0.0,
                            stand_half_size: H,
                        }),
                        ..default()
                    },
                    Transform::from_xyz(
                        BLOCK_LEFT - half.x - 0.5,
                        FLOOR_TOP + 4.5 * TILE + half.y,
                        0.0,
                    ),
                    GlobalTransform::default(),
                ))
                .id();
            let mut climbed = false;
            for _ in 0..40 {
                app.update();
                climbed |= app
                    .world()
                    .get::<Player>(player)
                    .unwrap()
                    .ledge_climb
                    .is_some();
            }
            climbed
        };

        assert!(
            run(false),
            "Kontrol: yuvarlanmayan oyuncu bu konumda kenara tutunur"
        );
        assert!(!run(true), "Yuvarlanırken kenara tutunma başlamamalı");
    }

    #[test]
    fn test_roll_no_jump_while_rolling() {
        let run = |rolling: bool| {
            let mut app = jump_app();
            let half = if rolling { R } else { H };
            let player = app
                .world_mut()
                .spawn((
                    Player {
                        is_grounded: true,
                        jump_buffer: 0.15,
                        half_size: half,
                        roll: rolling.then_some(Roll {
                            dir: 1.0,
                            elapsed: 0.0,
                            stand_half_size: H,
                        }),
                        ..default()
                    },
                    Transform::from_xyz(0.0, FLOOR_TOP + half.y, 0.0),
                    GlobalTransform::default(),
                ))
                .id();
            let mut max_feet = FLOOR_TOP;
            for _ in 0..8 {
                app.update();
                let y = app.world().get::<Transform>(player).unwrap().translation.y;
                max_feet = f32::max(max_feet, y - half.y);
            }
            max_feet - FLOOR_TOP
        };

        assert!(
            run(false) > TILE,
            "Kontrol: yuvarlanmayan oyuncu zıplar, yükseklik = {} px",
            run(false)
        );
        assert!(
            run(true) < 0.05,
            "Yuvarlanırken zıplama başlamamalı, ayaklar {} px yükseldi",
            run(true)
        );
    }

    #[test]
    fn test_roll_ignores_drop_through_request() {
        let run = |rolling: bool| {
            let mut app = drop_app();
            let half = if rolling { R } else { H };
            let player = app
                .world_mut()
                .spawn((
                    Player {
                        is_grounded: true,
                        drop_through_timer: DROP_THROUGH_TIME,
                        half_size: half,
                        roll: rolling.then_some(Roll {
                            dir: 1.0,
                            elapsed: 0.0,
                            stand_half_size: H,
                        }),
                        ..default()
                    },
                    Transform::from_xyz(0.0, PLATFORM_TOP + half.y, 0.0),
                    GlobalTransform::default(),
                ))
                .id();
            for _ in 0..30 {
                app.update();
            }
            app.world().get::<Transform>(player).unwrap().translation.y - half.y
        };

        assert!(
            run(false) < PLATFORM_TOP - TILE,
            "Kontrol: yuvarlanmayan oyuncu platformdan iner, ayak y = {}",
            run(false)
        );
        assert!(
            (run(true) - PLATFORM_TOP).abs() < 0.1,
            "Yuvarlanırken platformdan inilmemeli, ayak y = {}",
            run(true)
        );
    }

    #[test]
    fn test_roll_input_sets_buffer() {
        for key in [KeyCode::ShiftLeft, KeyCode::KeyL] {
            let (mut app, player) = input_app(&[key]);
            app.update();
            let state = app.world().get::<Player>(player).unwrap();
            assert_eq!(
                state.roll_buffer, ROLL_BUFFER_TIME,
                "{:?} yuvarlanma isteği yazmalı, çıkan {}",
                key, state.roll_buffer
            );
            assert_eq!(state.jump_buffer, 0.0, "{:?} zıplama isteği yazmamalı", key);
        }

        let (mut app, player) = input_app(&[KeyCode::KeyD, KeyCode::Space]);
        app.update();
        let buffer = app.world().get::<Player>(player).unwrap().roll_buffer;
        assert_eq!(
            buffer, 0.0,
            "Roll tuşu basılmadan istek yazılmamalı, çıkan {}",
            buffer
        );
    }

    #[test]
    fn test_roll_input_facing_remembers_last_direction() {
        let (mut app, player) = input_app(&[]);
        let facing = |app: &App| app.world().get::<Player>(player).unwrap().facing;

        app.update();
        assert_eq!(
            facing(&app),
            1.0,
            "Hiç tuşa basılmadan bakış yönü +1 olmalı"
        );

        for (key, dir) in [
            (KeyCode::KeyA, -1.0),
            (KeyCode::KeyD, 1.0),
            (KeyCode::ArrowLeft, -1.0),
            (KeyCode::ArrowRight, 1.0),
        ] {
            press(&mut app, key);
            app.update();
            assert_eq!(
                facing(&app),
                dir,
                "{:?} basılıyken bakış yönü {} olmalı",
                key,
                dir
            );

            release(&mut app, key);
            app.update();
            let state = app.world().get::<Player>(player).unwrap();
            assert_eq!(
                state.move_dir, 0.0,
                "{:?} bırakılınca move_dir sıfırlanmalı",
                key
            );
            assert_eq!(
                state.facing, dir,
                "{:?} bırakılınca bakış yönü {} kalmalı, çıkan {}",
                key, dir, state.facing
            );
        }
    }

    #[test]
    fn test_roll_body_sprite_follows_hitbox() {
        let mut app = App::new();
        app.add_systems(Update, sync_player_body);
        let player = app
            .world_mut()
            .spawn((
                Player {
                    half_size: R,
                    ..default()
                },
                Transform::default(),
            ))
            .id();
        let body = app
            .world_mut()
            .spawn((PlayerBody, Transform::default(), ChildOf(player)))
            .id();

        for half in [R, H] {
            app.world_mut().get_mut::<Player>(player).unwrap().half_size = half;
            app.update();
            let t = app.world().get::<Transform>(body).unwrap();
            let height = PLAYER_BODY_SIZE.y * t.scale.y;
            let bottom = t.translation.y - height / 2.0;
            assert!(
                (bottom + half.y).abs() < 1e-3,
                "Gövdenin tabanı kutunun tabanında (y = {}) olmalı, çıkan {}",
                -half.y,
                bottom
            );
            assert!(
                (height - PLAYER_BODY_SIZE.y * half.y / H.y).abs() < 1e-3,
                "Gövde kutuyla aynı oranda kısalmalı: beklenen {}, çıkan {}",
                PLAYER_BODY_SIZE.y * half.y / H.y,
                height
            );
        }
        let standing = *app.world().get::<Transform>(body).unwrap();
        assert_eq!(standing.scale, Vec3::ONE, "Ayaktayken gövde ölçeklenmemeli");
        assert!(
            (standing.translation.y - (PLAYER_BODY_SIZE.y / 2.0 - PLAYER_HALF_SIZE.y)).abs() < 1e-4,
            "Ayaktayken gövde init_player'daki konumunda olmalı, çıkan {}",
            standing.translation.y
        );
    }

    #[test]
    fn test_roll_dead_end_tunnel_can_be_escaped_by_reversing() {
        // Alçak tünel x = 40..104, sonunda duvar (sol yüzü x = 104). Tavan duvarın üstünü de kapatır.
        let tunnel_left = 40.0;
        let wall_left = tunnel_left + 4.0 * TILE;
        let mut app = roll_app();
        spawn_floor(&mut app, -20, 20, 0.0);
        spawn_low_ceiling(&mut app, tunnel_left, 5);
        for row in 1..=2 {
            spawn_wall(&mut app, wall_left + TILE / 2.0, row as f32 * TILE);
        }
        let player = spawn_roller(&mut app, tunnel_left - H.x - 2.0);
        press(&mut app, KeyCode::ShiftLeft);

        // Süre dolmadan ters yöne kısa bir dokunuş: yön kilitli, facing sola döner ama roll sağa sürer.
        let mut samples = Vec::new();
        for i in 0..80 {
            if i == 3 {
                press(&mut app, KeyCode::KeyA);
            }
            if i == 5 {
                release(&mut app, KeyCode::KeyA);
            }
            samples.push(roll_step(&mut app, player));
        }
        let stuck_x = wall_left - R.x;
        let stuck = samples.last().unwrap();
        assert!(
            stuck.rolling,
            "Çıkmaz tünelde ayağa kalkılamaz: oyuncu yuvarlanmaya devam etmeli"
        );
        assert!(
            (stuck.x - stuck_x).abs() < 0.1,
            "Tuş basılı değilken oyuncu duvara dayalı kalmalı: beklenen x ~ {}, çıkan {:.2}",
            stuck_x,
            stuck.x
        );

        // İlk yön basılıyken de bir şey değişmez.
        press(&mut app, KeyCode::KeyD);
        let pushing = *roll_run(&mut app, player, 20).last().unwrap();
        assert!(
            pushing.rolling && (pushing.x - stuck_x).abs() < 0.1,
            "Duvara doğru basarken oyuncu dayalı kalmalı: beklenen x ~ {}, çıkan {:.2}",
            stuck_x,
            pushing.x
        );

        // Ters yön: uzayan roll döner, tünelden çıkar, yer bulduğu ilk adımda ayağa kalkar.
        release(&mut app, KeyCode::KeyD);
        press(&mut app, KeyCode::KeyA);
        let mut prev_x = pushing.x;
        let mut stood = None;
        for i in 0..60 {
            let s = roll_step(&mut app, player);
            if !s.rolling {
                stood = Some(s);
                break;
            }
            assert!(
                (s.x - prev_x + ROLL_STEP).abs() < 1e-3,
                "Geri dönüş adımı {}: sola roll hızıyla gidilmeli: beklenen {:.3} px, çıkan {:.3} px",
                i,
                -ROLL_STEP,
                s.x - prev_x
            );
            assert_eq!(
                s.half, R,
                "Geri dönüş adımı {}: tünelin içinde kutu küçük kalmalı, çıkan {:?}",
                i, s.half
            );
            prev_x = s.x;
        }
        let stood = stood
            .expect("Ters yöne basınca oyuncu tünelden çıkıp ayağa kalkmalı (60 adımda kalkmadı)");
        assert_eq!(
            stood.half, H,
            "Tünelden çıkınca kutu geri dönmeli, çıkan {:?}",
            stood.half
        );
        assert!(
            stood.x + H.x <= tunnel_left + 0.2,
            "Oyuncu tünelin dışında ayağa kalkmalı: ön yüz x = {:.2}, tünel ağzı x = {}",
            stood.x + H.x,
            tunnel_left
        );
        assert!(
            stood.x + H.x >= tunnel_left - ROLL_STEP - 2.0,
            "Oyuncu yer bulduğu ilk adımda ayağa kalkmalı: ön yüz x = {:.2}, tünel ağzı x = {}",
            stood.x + H.x,
            tunnel_left
        );
        assert!(
            (stood.feet - FLOOR_TOP).abs() < 0.05,
            "Ayaklar zeminde kalmalı, çıkan {:.3}",
            stood.feet
        );
    }

    // Düz zeminde yuvarlanır; `jump_at` adımında Space'e basar. (yuvarlanırken en yüksek ayak, sonrasında en yüksek ayak) döner.
    #[test]
    fn test_roll_cancel_jump_fires_on_the_press_step() {
        // Roll 23 adım sürer; zıplama hangi adımda basılırsa basılsın anında işlenir.
        for jump_at in [2usize, 12, 20] {
            let mut app = roll_app();
            spawn_floor(&mut app, -20, 20, 0.0);
            let player = spawn_roller(&mut app, 0.0);
            press(&mut app, KeyCode::ShiftLeft);
            let before = *roll_run(&mut app, player, jump_at).last().unwrap();
            assert!(
                before.rolling,
                "Kontrol: {} adım sonra oyuncu hâlâ yuvarlanıyor olmalı",
                jump_at
            );

            press(&mut app, KeyCode::Space);
            let s = roll_step(&mut app, player);
            assert!(
                !s.rolling,
                "Adım {}: zıplama basılınca roll aynı adımda bozulmalı",
                jump_at
            );
            assert_eq!(
                s.half, H,
                "Adım {}: bozulan roll ayaktaki kutuyu geri vermeli, çıkan {:?}",
                jump_at, s.half
            );
            assert!(
                s.feet - FLOOR_TOP > 1.0,
                "Adım {}: zıplama aynı adımda başlamalı, ayaklar {:.3} px yükseldi",
                jump_at,
                s.feet - FLOOR_TOP
            );

            let apex = roll_run(&mut app, player, 40)
                .iter()
                .map(|s| s.feet - FLOOR_TOP)
                .fold(0.0, f32::max);
            assert!(
                apex >= JUMP_APEX_MIN,
                "Adım {}: roll'u bozan zıplama tam zıplama olmalı, tepe {:.2} px",
                jump_at,
                apex
            );
        }
    }

    #[test]
    fn test_roll_cancel_jump_is_ignored_in_the_air() {
        // Üst zeminin sağ kenarı x = 40; alt zemin 4 tile aşağıda.
        let mut app = roll_app();
        spawn_floor(&mut app, -8, 2, 0.0);
        spawn_floor(&mut app, 0, 30, -4.0 * TILE);
        let player = spawn_roller(&mut app, 10.0);
        press(&mut app, KeyCode::ShiftLeft);

        let mut s = roll_step(&mut app, player);
        let mut steps = 1;
        while s.grounded {
            s = roll_step(&mut app, player);
            steps += 1;
            assert!(steps < 40, "Kontrol: oyuncu yuvarlanarak kenardan çıkmalı");
        }
        assert!(s.rolling, "Kontrol: havaya çıkarken roll sürüyor olmalı");

        press(&mut app, KeyCode::Space);
        let next = roll_step(&mut app, player);
        assert!(
            next.rolling,
            "Havada basılan zıplama roll'u bozmamalı (yerde değilken zıplanamaz)"
        );
        assert_eq!(
            next.half, R,
            "Havada roll sürerken kutu küçük kalmalı, çıkan {:?}",
            next.half
        );
    }

    #[test]
    fn test_roll_start_clears_jump_pressed_on_the_same_step() {
        // Shift + Space aynı adımda: roll kazanır. Bekleyen zıplama isteği silinmezse
        // bir sonraki adımda roll'u bozar.
        let mut app = roll_app();
        spawn_floor(&mut app, -20, 20, 0.0);
        let player = spawn_roller(&mut app, 0.0);
        press(&mut app, KeyCode::ShiftLeft);
        press(&mut app, KeyCode::Space);

        for (i, s) in roll_run(&mut app, player, 10).iter().enumerate() {
            assert!(
                s.rolling,
                "Adım {}: roll ile aynı adımda basılan zıplama roll'u bozmamalı",
                i
            );
            assert!(
                (s.feet - FLOOR_TOP).abs() < 0.05,
                "Adım {}: ayaklar zeminde kalmalı, ayak y = {:.3}",
                i,
                s.feet
            );
        }
    }

    // Gerçek PlayerPlugin: zincirin sırası burada sınanır. Oyuncu, MovementWorld taşıyan
    // dünya entity'sinin çocuğu (players_adopted_by_world geçsin). Tuşlar 3 FixedUpdate adımı basılı kalır.
    fn plugin_roll(keys: &[KeyCode]) -> RollSample {
        let mut app = App::new();
        let mut time = Time::<Fixed>::default();
        time.advance_by(std::time::Duration::from_secs_f32(FIXED_DT));
        app.insert_resource(time);
        app.insert_resource(ButtonInput::<KeyCode>::default());
        app.add_plugins(PlayerPlugin);
        spawn_floor(&mut app, -20, 20, 0.0);
        let world = app
            .world_mut()
            .spawn((Transform::default(), MovementWorld))
            .id();
        let player = app
            .world_mut()
            .spawn((
                Player {
                    is_grounded: true,
                    ..default()
                },
                Transform::from_xyz(0.0, FLOOR_TOP + H.y, 0.0),
                GlobalTransform::default(),
                ChildOf(world),
            ))
            .id();
        for key in keys {
            press(&mut app, *key);
        }
        for _ in 0..3 {
            app.world_mut().run_schedule(FixedUpdate);
            // InputPlugin'in yaptığı gibi just_pressed'i adım sonunda temizle.
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .clear();
        }
        roll_sample(&app, player)
    }

    #[test]
    fn test_roll_plugin_runs_player_roll_between_input_and_gravity() {
        let s = plugin_roll(&[KeyCode::ShiftLeft]);

        assert!(
            s.rolling,
            "player_roll zincire player_input'tan sonra, player_gravity_and_jump'tan önce eklenmeli (roll hiç başlamadı)"
        );
        assert!(
            (s.x - 3.0 * ROLL_STEP).abs() < 1e-3,
            "player_roll zincire player_input'tan sonra, player_gravity_and_jump'tan önce eklenmeli: 3 adımda {:.3} px gidilmeli, çıkan {:.3} px",
            3.0 * ROLL_STEP,
            s.x
        );
    }

    #[test]
    fn test_roll_plugin_roll_beats_jump_pressed_on_the_same_step() {
        // Sıra yanlışsa (roll, yerçekiminden sonra) aynı adımdaki zıplama önce çalışır ve roll hiç başlamaz.
        let s = plugin_roll(&[KeyCode::ShiftLeft, KeyCode::Space]);

        assert!(
            s.rolling,
            "player_roll, player_gravity_and_jump'tan önce koşmalı: aynı adımda basılan zıplama roll'u engelledi"
        );
        assert!(
            (s.feet - FLOOR_TOP).abs() < 0.05,
            "player_roll, player_gravity_and_jump'tan önce koşmalı: yuvarlanırken ayaklar zeminde (y = {}) kalmalı, çıkan {:.3}",
            FLOOR_TOP,
            s.feet
        );
        assert!(
            (s.x - 3.0 * ROLL_STEP).abs() < 1e-3,
            "Roll + zıplama aynı adımda: 3 adımda {:.3} px yuvarlanılmalı, çıkan {:.3} px",
            3.0 * ROLL_STEP,
            s.x
        );
    }

    // Salih'e bildirilecek ölçüm: cargo test roll_measurement -- --nocapture
    #[test]
    fn test_roll_measurement_report() {
        let roll = roll_on_flat_ground(&[], 1.0);
        println!(
            "ÖLÇÜM | roll: {:.2} px ({:.2} tile) | süre: {:.3} sn",
            roll.travelled(),
            roll.travelled() / TILE,
            roll.duration()
        );
        assert!(roll.rolling_steps() > 0, "Ölçüm için yuvarlanma başlamalı");
    }

    // ---------------------------------------------------------------- Merdiven

    // Merdiven sütununun merkezi x = 0: sütun x -8..8. Satır r'nin karo merkezi y = r * TILE.
    // Standart sahne: zemin + 1..=8 satırlarında merdiven (alt kenar zeminde, üst kenar LADDER_TOP).
    const LADDER_X: f32 = 0.0;
    const LADDER_TOP: f32 = FLOOR_TOP + 8.0 * TILE;
    // Bir fizik adımında tırmanılan yol (px).
    const CLIMB_STEP: f32 = LADDER_CLIMB_SPEED * FIXED_DT;

    // `x` merkezli sütunda, verilen satırlardaki merdiven karoları.
    fn ladder_col(x: f32, rows: &[i32]) -> Vec<Rect> {
        rows.iter()
            .map(|row| Rect::from_center_size(Vec2::new(x, *row as f32 * TILE), Vec2::splat(TILE)))
            .collect()
    }

    // Ayakları `feet` hizasında duran H boyutlu kutunun merkezi.
    fn at_feet(x: f32, feet: f32) -> Vec2 {
        Vec2::new(x, feet + H.y)
    }

    // ---- ladder_tile_above (tesisat)

    #[test]
    fn test_ladder_tile_above_finds_the_tile_stacked_on_top() {
        let ladders = ladder_col(0.0, &[3, 1, 2]);

        assert_eq!(ladder_tile_above(ladders[1], &ladders), Some(ladders[2]));
        assert_eq!(ladder_tile_above(ladders[2], &ladders), Some(ladders[0]));
        assert_eq!(
            ladder_tile_above(ladders[0], &ladders),
            None,
            "En üst karonun üstünde karo yok"
        );
    }

    #[test]
    fn test_ladder_tile_above_ignores_gaps_and_other_columns() {
        let mut ladders = ladder_col(0.0, &[1, 3]);
        ladders.extend(ladder_col(TILE, &[2]));

        assert_eq!(
            ladder_tile_above(ladders[0], &ladders),
            None,
            "Bir satır boşluk var ve yan sütundaki karo sayılmaz"
        );
    }

    // ---- find_ladder

    #[test]
    fn test_ladder_find_overlapping_column_returns_center_and_top() {
        let ladders = ladder_col(LADDER_X, &[1, 2, 3, 4, 5]);
        let top = FLOOR_TOP + 5.0 * TILE;

        let contact = find_ladder(at_feet(3.0, FLOOR_TOP), H, &ladders);

        assert_eq!(
            contact,
            Some(LadderContact {
                center_x: LADDER_X,
                top
            }),
            "Sütunun içinde, karolarla çakışan kutu merdiveni bulmalı"
        );
    }

    #[test]
    fn test_ladder_find_none_when_center_is_outside_the_column() {
        let ladders = ladder_col(LADDER_X, &[1, 2, 3, 4, 5]);

        // Kutu 1.6 tile genişliğinde: merkez sütunun dışındayken de karoyla çakışır.
        for x in [9.0, -9.0, 20.0] {
            assert_eq!(
                find_ladder(at_feet(x, FLOOR_TOP), H, &ladders),
                None,
                "Merkez x = {} sütunun (x -8..8) dışında: kutu çakışsa da merdiven sayılmamalı",
                x
            );
        }
    }

    #[test]
    fn test_ladder_find_column_includes_left_edge_excludes_right_edge() {
        let ladders = ladder_col(LADDER_X, &[1, 2, 3]);

        assert!(
            find_ladder(at_feet(-8.0, FLOOR_TOP), H, &ladders).is_some(),
            "Sol kenar (x = -8) sütuna dahil"
        );
        assert!(
            find_ladder(at_feet(8.0, FLOOR_TOP), H, &ladders).is_none(),
            "Sağ kenar (x = 8) sütuna dahil değil"
        );

        // Yan yana iki sütunun sınırında yalnızca sağdaki sütun aday olur.
        let mut two = ladder_col(LADDER_X, &[1, 2, 3]);
        two.extend(ladder_col(LADDER_X + TILE, &[1, 2, 3, 4]));
        assert_eq!(
            find_ladder(at_feet(8.0, FLOOR_TOP), H, &two),
            Some(LadderContact {
                center_x: LADDER_X + TILE,
                top: FLOOR_TOP + 4.0 * TILE
            }),
            "x = 8 sınırı sağdaki sütuna (merkez 16) aittir"
        );
    }

    #[test]
    fn test_ladder_find_touching_edges_is_not_a_contact() {
        let ladders = ladder_col(LADDER_X, &[1, 2, 3, 4, 5]);
        let top = FLOOR_TOP + 5.0 * TILE;

        // Merdivenin üstünde durmak: ayaklar tam üst kenarda ya da kıl payı yukarıda/aşağıda.
        for feet in [top, top + 0.01, top - 0.05] {
            assert_eq!(
                find_ladder(at_feet(LADDER_X, feet), H, &ladders),
                None,
                "Ayak y = {}: üst kenara temas çakışma değil (rect_is_free ölçüsü)",
                feet
            );
        }
        assert!(
            find_ladder(at_feet(LADDER_X, top - 0.5), H, &ladders).is_some(),
            "Ayaklar üst kenarın 0.5 px altında: artık çakışıyor"
        );

        // Merdivenin altında: kafa alt kenara (y = 8) değiyor.
        let head_at = |head: f32| Vec2::new(LADDER_X, head - H.y);
        assert_eq!(
            find_ladder(head_at(FLOOR_TOP), H, &ladders),
            None,
            "Kafa alt kenara değiyor: çakışma değil"
        );
        assert!(
            find_ladder(head_at(FLOOR_TOP + 0.5), H, &ladders).is_some(),
            "Kafa alt kenarın 0.5 px üstünde: çakışıyor"
        );
    }

    #[test]
    fn test_ladder_find_top_is_the_top_of_the_whole_run() {
        // Kutu yalnızca 1..4 satırlarıyla çakışır; tepe 8. satırın üstü. Karolar karışık sırada.
        let ladders = ladder_col(LADDER_X, &[5, 2, 8, 1, 7, 3, 6, 4]);

        let contact = find_ladder(at_feet(LADDER_X, FLOOR_TOP), H, &ladders)
            .expect("Kutu merdivenle çakışıyor");

        assert_eq!(
            contact.top, LADDER_TOP,
            "top, kutunun değdiği karonun değil sütunun kesintisiz tepesinin üst kenarı olmalı"
        );
    }

    #[test]
    fn test_ladder_find_top_stops_at_a_gap() {
        // 4. ve 5. satır boş: kutu (kafa y = 68.8) yalnızca alt parçaya değiyor.
        let ladders = ladder_col(LADDER_X, &[7, 1, 6, 2, 3]);

        let contact = find_ladder(at_feet(LADDER_X, FLOOR_TOP), H, &ladders)
            .expect("Kutu alt parçayla çakışıyor");

        assert_eq!(
            contact.top,
            FLOOR_TOP + 3.0 * TILE,
            "Boşluğun üstündeki parça sayılmamalı"
        );
    }

    #[test]
    fn test_ladder_find_starts_from_the_highest_overlapping_tile() {
        // 3. satır boş. Kutu 1, 2 ve 4. satırlarla çakışır: en üstteki adaydan (4) tırmanılır.
        let top = FLOOR_TOP + 5.0 * TILE;
        for rows in [[1, 2, 4, 5], [4, 5, 1, 2], [5, 2, 4, 1]] {
            let ladders = ladder_col(LADDER_X, &rows);
            let contact = find_ladder(at_feet(LADDER_X, FLOOR_TOP), H, &ladders)
                .expect("Kutu merdivenle çakışıyor");
            assert_eq!(
                contact.top, top,
                "Karo sırası {:?}: en üstteki adaydan başlanmalı",
                rows
            );
        }
    }

    #[test]
    fn test_ladder_find_ignores_a_taller_neighbour_column() {
        let mut ladders = ladder_col(LADDER_X + TILE, &[1, 2, 3, 4, 5, 6, 7, 8]);
        ladders.extend(ladder_col(LADDER_X, &[1, 2, 3]));

        let contact = find_ladder(at_feet(LADDER_X, FLOOR_TOP), H, &ladders);

        assert_eq!(
            contact,
            Some(LadderContact {
                center_x: LADDER_X,
                top: FLOOR_TOP + 3.0 * TILE
            }),
            "Yan sütun daha uzun olsa da oyuncunun kendi sütunu ölçülür"
        );
    }

    #[test]
    fn test_ladder_find_uses_the_given_half_size() {
        let ladders = ladder_col(LADDER_X, &[1, 2, 3, 4, 5]);
        let top = FLOOR_TOP + 5.0 * TILE;
        // Merkez tepenin 12 px üstünde.
        let pos = Vec2::new(LADDER_X, top + 12.0);

        assert_eq!(
            find_ladder(pos, Vec2::new(4.0, 4.0), &ladders),
            None,
            "8 px yüksekliğindeki kutu merdivene uzanmıyor"
        );
        assert!(
            find_ladder(pos, Vec2::new(4.0, 20.0), &ladders).is_some(),
            "40 px yüksekliğindeki kutu merdivene uzanıyor"
        );
        assert!(
            find_ladder(pos, H, &ladders).is_some(),
            "Ayaktaki oyuncu kutusu merdivene uzanıyor"
        );
    }

    #[test]
    fn test_ladder_find_none_without_ladders() {
        assert_eq!(find_ladder(at_feet(0.0, FLOOR_TOP), H, &[]), None);
    }

    // ---- ladder_top_tiles

    fn sorted_tiles(mut tiles: Vec<Rect>) -> Vec<(f32, f32)> {
        tiles.sort_by(|a, b| {
            (a.center().x, a.center().y)
                .partial_cmp(&(b.center().x, b.center().y))
                .unwrap()
        });
        tiles.iter().map(|t| (t.center().x, t.center().y)).collect()
    }

    #[test]
    fn test_ladder_top_tiles_single_column_has_one_top() {
        // Karışık sırada 1..=5.
        let ladders = ladder_col(LADDER_X, &[3, 5, 1, 4, 2]);

        let tops = ladder_top_tiles(&ladders);

        assert_eq!(
            tops,
            vec![ladders[1]],
            "Yalnızca en üstteki karo (5. satır) tepedir ve aynı Rect olarak dönmeli"
        );
    }

    #[test]
    fn test_ladder_top_tiles_each_column_has_its_own_top() {
        // Yan yana iki sütun: soldaki 3, sağdaki 5 karo. Soldakinin tepesinin yanında karo var.
        let mut ladders = ladder_col(LADDER_X, &[1, 2, 3]);
        ladders.extend(ladder_col(LADDER_X + TILE, &[1, 2, 3, 4, 5]));

        let tops = sorted_tiles(ladder_top_tiles(&ladders));

        assert_eq!(
            tops,
            vec![(LADDER_X, 3.0 * TILE), (LADDER_X + TILE, 5.0 * TILE)],
            "Her sütunun en üst karosu tepedir; yandaki karo 'üstünde' sayılmaz"
        );
    }

    #[test]
    fn test_ladder_top_tiles_gap_makes_two_tops() {
        let ladders = ladder_col(LADDER_X, &[1, 2, 5, 6]);

        let tops = sorted_tiles(ladder_top_tiles(&ladders));

        assert_eq!(
            tops,
            vec![(LADDER_X, 2.0 * TILE), (LADDER_X, 6.0 * TILE)],
            "Boşluğun altındaki parçanın en üst karosu da tepedir"
        );
    }

    #[test]
    fn test_ladder_top_tiles_empty_and_single() {
        assert!(ladder_top_tiles(&[]).is_empty(), "Merdiven yoksa tepe yok");

        let one = ladder_col(LADDER_X, &[4]);
        assert_eq!(ladder_top_tiles(&one), one, "Tek karo kendi tepesidir");
    }

    // ---- player_input: dikey niyet (tesisat)

    #[test]
    fn test_ladder_input_writes_climb_dir_from_held_keys() {
        let cases: [(&[KeyCode], f32); 7] = [
            (&[], 0.0),
            (&[KeyCode::KeyW], 1.0),
            (&[KeyCode::ArrowUp], 1.0),
            (&[KeyCode::KeyS], -1.0),
            (&[KeyCode::ArrowDown], -1.0),
            (&[KeyCode::KeyW, KeyCode::KeyS], 0.0),
            (&[KeyCode::Space], 0.0),
        ];
        for (keys, expected) in cases {
            let (mut app, player) = input_app(keys);
            app.update();
            let state = app.world().get::<Player>(player).unwrap();
            assert_eq!(
                state.climb_dir, expected,
                "Tuşlar {:?}: climb_dir {} olmalı",
                keys, expected
            );
        }
    }

    #[test]
    fn test_ladder_input_climb_dir_resets_when_key_is_released() {
        let (mut app, player) = input_app(&[KeyCode::KeyW]);
        app.update();
        release(&mut app, KeyCode::KeyW);
        app.update();

        let state = app.world().get::<Player>(player).unwrap();
        assert_eq!(state.climb_dir, 0.0, "Tuş bırakılınca climb_dir sıfırlanmalı");
    }

    // ---- player_ladder: tek adım (yalnızca durum makinesi)

    fn spawn_ladder(app: &mut App, x: f32, y: f32) {
        app.world_mut().spawn((
            crate::colliders::Ladder,
            Transform::from_xyz(x, y, 0.0),
            GlobalTransform::from_xyz(x, y, 0.0),
        ));
    }

    // `x` merkezli sütunda `from..=to` satırlarına merdiven karosu.
    fn spawn_ladder_column(app: &mut App, x: f32, from: i32, to: i32) {
        for row in from..=to {
            spawn_ladder(app, x, row as f32 * TILE);
        }
    }

    // Standart sahne: 21 karo zemin + LADDER_X sütununda 1..=8 satırlarında merdiven.
    fn ladder_scene(app: &mut App) {
        spawn_floor(app, -10, 10, 0.0);
        spawn_ladder_column(app, LADDER_X, 1, 8);
    }

    // Yalnızca player_ladder: tek adımın yazdığı değerleri fizik karışmadan okumak için.
    fn ladder_only_app() -> App {
        let mut app = App::new();
        let mut time = Time::<Fixed>::default();
        time.advance_by(std::time::Duration::from_secs_f32(FIXED_DT));
        app.insert_resource(time);
        app.add_systems(Update, player_ladder);
        app
    }

    #[derive(Clone, Copy, Debug)]
    struct LadderSample {
        pos: Vec2,
        feet: f32, // dünya y'si, o anki half_size'a göre
        vel: Vec2,
        on_ladder: bool,
        grounded: bool,
        jump_buffer: f32,
        drop_timer: f32,
        rolling: bool,
        ledge: bool,
    }

    fn ladder_sample(app: &App, player: Entity) -> LadderSample {
        let pos = app
            .world()
            .get::<Transform>(player)
            .unwrap()
            .translation
            .truncate();
        let state = app.world().get::<Player>(player).unwrap();
        LadderSample {
            pos,
            feet: pos.y - state.half_size.y,
            vel: state.velocity,
            on_ladder: state.on_ladder,
            grounded: state.is_grounded,
            jump_buffer: state.jump_buffer,
            drop_timer: state.drop_through_timer,
            rolling: state.roll.is_some(),
            ledge: state.ledge_climb.is_some(),
        }
    }

    // `scene` dünyayı kurar, oyuncu `pos` merkezinde doğar, player_ladder bir kez koşar.
    fn ladder_state_step(scene: impl Fn(&mut App), state: Player, pos: Vec2) -> LadderSample {
        let mut app = ladder_only_app();
        scene(&mut app);
        let player = app
            .world_mut()
            .spawn((
                state,
                Transform::from_xyz(pos.x, pos.y, 0.0),
                GlobalTransform::default(),
            ))
            .id();
        app.update();
        ladder_sample(&app, player)
    }

    const CLIMB_UP: Vec2 = Vec2::new(0.0, LADDER_CLIMB_SPEED);
    const CLIMB_DOWN: Vec2 = Vec2::new(0.0, -LADDER_CLIMB_SPEED);

    #[test]
    fn test_ladder_state_grab_up_from_floor_and_from_air() {
        // (ad, yerde mi, konum)
        let cases = [
            ("zeminde, merdivenin dibinde", true, at_feet(3.0, FLOOR_TOP)),
            ("havada, merdivenin ortasında", false, at_feet(-5.0, FLOOR_TOP + 50.0)),
        ];
        for (name, grounded, pos) in cases {
            let s = ladder_state_step(
                ladder_scene,
                Player {
                    climb_dir: 1.0,
                    is_grounded: grounded,
                    jump_buffer: 0.15,
                    velocity: Vec2::new(96.0, -200.0),
                    ..default()
                },
                pos,
            );

            assert!(s.on_ladder, "{}: yukarı basılıyken merdivene tutunmalı", name);
            assert!(!s.grounded, "{}: tutununca is_grounded false olmalı", name);
            assert_eq!(
                s.jump_buffer, 0.0,
                "{}: W / ArrowUp'ın yazdığı zıplama isteği silinmeli",
                name
            );
            assert_eq!(
                s.vel, CLIMB_UP,
                "{}: hız (0, climb_dir * LADDER_CLIMB_SPEED) olmalı",
                name
            );
            assert_eq!(s.pos, pos, "{}: tutunma adımında konuma dokunulmamalı", name);
        }
    }

    #[test]
    fn test_ladder_state_no_grab_without_up_input() {
        // (ad, climb_dir, yerde mi, konum)
        let cases = [
            ("tuş yok, zeminde", 0.0, true, at_feet(0.0, FLOOR_TOP)),
            ("tuş yok, havada", 0.0, false, at_feet(0.0, FLOOR_TOP + 50.0)),
            ("aşağı, havada", -1.0, false, at_feet(0.0, FLOOR_TOP + 50.0)),
            ("aşağı, merdivenin dibinde zeminde", -1.0, true, at_feet(0.0, FLOOR_TOP + 0.01)),
            ("aşağı, merdivesiz zeminde", -1.0, true, at_feet(60.0, FLOOR_TOP + 0.01)),
        ];
        for (name, climb_dir, grounded, pos) in cases {
            let s = ladder_state_step(
                ladder_scene,
                Player {
                    climb_dir,
                    is_grounded: grounded,
                    jump_buffer: 0.1,
                    velocity: Vec2::new(96.0, -20.0),
                    ..default()
                },
                pos,
            );

            assert!(!s.on_ladder, "{}: tutunmamalı", name);
            assert_eq!(s.grounded, grounded, "{}: is_grounded değişmemeli", name);
            assert_eq!(s.jump_buffer, 0.1, "{}: jump_buffer'a dokunulmamalı", name);
            assert_eq!(
                s.vel,
                Vec2::new(96.0, -20.0),
                "{}: hıza dokunulmamalı",
                name
            );
            assert_eq!(s.pos, pos, "{}: konuma dokunulmamalı", name);
        }
    }

    #[test]
    fn test_ladder_state_no_grab_when_center_is_outside_the_column() {
        // Merkez x = 9: kutu merdivenle çakışıyor ama merkez sütunun dışında.
        let s = ladder_state_step(
            ladder_scene,
            Player {
                climb_dir: 1.0,
                ..default()
            },
            at_feet(9.0, FLOOR_TOP + 50.0),
        );

        assert!(!s.on_ladder, "Merkez sütunun dışındayken tutunmamalı");
    }

    #[test]
    fn test_ladder_state_no_grab_while_rolling_ledge_climbing_or_dropping() {
        // Kontrol: aynı konumda, engelsiz oyuncu tutunur.
        let pos = Vec2::new(LADDER_X, FLOOR_TOP + 40.0);
        let control = ladder_state_step(
            ladder_scene,
            Player {
                climb_dir: 1.0,
                half_size: R,
                ..default()
            },
            pos,
        );
        assert!(control.on_ladder, "Kontrol: engel yokken tutunmalı");

        let rolling = ladder_state_step(
            ladder_scene,
            Player {
                climb_dir: 1.0,
                half_size: R,
                roll: Some(Roll {
                    dir: 1.0,
                    elapsed: 0.0,
                    stand_half_size: H,
                }),
                ..default()
            },
            pos,
        );
        assert!(!rolling.on_ladder, "Yuvarlanırken merdivene tutunulmaz");
        assert!(rolling.rolling, "Roll'a dokunulmamalı");

        let ledge = ladder_state_step(
            ladder_scene,
            Player {
                climb_dir: 1.0,
                half_size: R,
                ledge_climb: Some(LedgeClimb {
                    from: pos,
                    to: pos + Vec2::new(10.0, 40.0),
                    elapsed: 0.0,
                }),
                ..default()
            },
            pos,
        );
        assert!(!ledge.on_ladder, "Kenara tırmanırken merdivene tutunulmaz");
        assert!(ledge.ledge, "Kenar tırmanışına dokunulmamalı");

        let dropping = ladder_state_step(
            ladder_scene,
            Player {
                climb_dir: 1.0,
                half_size: R,
                drop_through_timer: 0.1,
                ..default()
            },
            pos,
        );
        assert!(
            !dropping.on_ladder,
            "İnme isteği sürerken (drop_through_timer > 0) merdivene tutunulmaz"
        );
    }

    // Standart sahne + merdivenin geçtiği platform sırası (4. satır, üst kenar y = 72).
    const CROSS_PLATFORM_TOP: f32 = 4.0 * TILE + TILE / 2.0;
    fn ladder_scene_with_platform_row(app: &mut App) {
        ladder_scene(app);
        for col in [-3, -2, -1, 1, 2, 3] {
            spawn_platform(app, col as f32 * TILE, 4.0 * TILE);
        }
    }

    #[test]
    fn test_ladder_state_grab_down_from_ladder_top_and_crossing_platform() {
        // (ad, sahne, ayak y)
        let cases: [(&str, fn(&mut App), f32); 2] = [
            ("merdivenin tepesinde", ladder_scene, LADDER_TOP + 0.01),
            (
                "merdivenin geçtiği platformda",
                ladder_scene_with_platform_row,
                CROSS_PLATFORM_TOP + 0.01,
            ),
        ];
        for (name, scene, feet) in cases {
            let pos = at_feet(3.0, feet);
            let s = ladder_state_step(
                scene,
                Player {
                    climb_dir: -1.0,
                    is_grounded: true,
                    jump_buffer: 0.1,
                    velocity: Vec2::new(96.0, 0.0),
                    ..default()
                },
                pos,
            );

            assert!(s.on_ladder, "{}: aşağı basınca merdivene girmeli", name);
            assert!(!s.grounded, "{}: tutununca is_grounded false olmalı", name);
            assert_eq!(s.jump_buffer, 0.0, "{}: jump_buffer silinmeli", name);
            assert_eq!(
                s.vel, CLIMB_DOWN,
                "{}: hız (0, -LADDER_CLIMB_SPEED) olmalı",
                name
            );
            assert_eq!(s.pos, pos, "{}: tutunma adımında konuma dokunulmamalı", name);
        }
    }

    #[test]
    fn test_ladder_state_no_grab_down_when_not_grounded() {
        let s = ladder_state_step(
            ladder_scene,
            Player {
                climb_dir: -1.0,
                is_grounded: false,
                ..default()
            },
            at_feet(LADDER_X, LADDER_TOP + 0.01),
        );

        assert!(
            !s.on_ladder,
            "Aşağı tutunma yalnızca yerdeyken (tepede dururken) olur"
        );
    }

    #[test]
    fn test_ladder_state_no_grab_down_when_ladder_is_only_above_the_feet() {
        // Merdiven platformun ÜSTÜNDE başlıyor (5..=9), platformun altında merdiven yok.
        let scene = |app: &mut App| {
            spawn_floor(app, -10, 10, 0.0);
            for col in -3..=3 {
                spawn_platform(app, col as f32 * TILE, 4.0 * TILE);
            }
            spawn_ladder_column(app, LADDER_X, 5, 9);
        };
        let pos = at_feet(LADDER_X, CROSS_PLATFORM_TOP + 0.01);

        let down = ladder_state_step(
            scene,
            Player {
                climb_dir: -1.0,
                is_grounded: true,
                ..default()
            },
            pos,
        );
        assert!(
            !down.on_ladder,
            "Ayakların altında merdiven yok: aşağı basmak tutundurmamalı (gövdenin merdivene değmesi yetmez)"
        );

        let up = ladder_state_step(
            scene,
            Player {
                climb_dir: 1.0,
                is_grounded: true,
                ..default()
            },
            pos,
        );
        assert!(up.on_ladder, "Kontrol: aynı yerde yukarı basmak tutundurur");
    }

    #[test]
    fn test_ladder_state_no_grab_down_when_walls_block_the_way_down() {
        // Merdivenin tepesi duvar zeminle aynı hizada, delik 1 karo: 1.6 karoluk oyuncu sığmaz.
        let scene = |app: &mut App| {
            ladder_scene(app);
            spawn_wall(app, LADDER_X - TILE, 8.0 * TILE);
            spawn_wall(app, LADDER_X + TILE, 8.0 * TILE);
        };

        let s = ladder_state_step(
            scene,
            Player {
                climb_dir: -1.0,
                is_grounded: true,
                velocity: Vec2::new(96.0, 0.0),
                ..default()
            },
            at_feet(LADDER_X, LADDER_TOP + 0.01),
        );

        assert!(
            !s.on_ladder,
            "Oyuncu aşağı sığmıyorsa (rect_is_free false) tutunmamalı"
        );
        assert_eq!(
            s.vel,
            Vec2::new(96.0, 0.0),
            "Tutunmadıysa hıza dokunulmamalı: oyuncu yürümeye devam eder"
        );
    }

    #[test]
    fn test_ladder_state_climbing_velocity_follows_climb_dir() {
        let pos = at_feet(LADDER_X, FLOOR_TOP + 40.0);
        for dir in [-1.0, 0.0, 1.0] {
            let s = ladder_state_step(
                ladder_scene,
                Player {
                    on_ladder: true,
                    climb_dir: dir,
                    // player_input yatay hızı yazmış, önceki adımdan dikey hız kalmış.
                    velocity: Vec2::new(96.0, 33.0),
                    ..default()
                },
                pos,
            );

            assert!(s.on_ladder, "climb_dir {}: merdivende kalmalı", dir);
            assert_eq!(
                s.vel,
                Vec2::new(0.0, dir * LADDER_CLIMB_SPEED),
                "climb_dir {}: yatay hız 0, dikey hız climb_dir * LADDER_CLIMB_SPEED olmalı",
                dir
            );
            assert_eq!(
                s.pos, pos,
                "climb_dir {}: konumu player_physics_sweep taşır, player_ladder değil",
                dir
            );
        }
    }

    #[test]
    fn test_ladder_state_snaps_x_to_column_center_when_free() {
        let s = ladder_state_step(
            ladder_scene,
            Player {
                on_ladder: true,
                ..default()
            },
            at_feet(5.0, FLOOR_TOP + 40.0),
        );

        assert!(s.on_ladder);
        assert_eq!(s.pos.x, LADDER_X, "Sütun merkezi boşken x oraya hizalanmalı");
        assert_eq!(
            s.pos.y,
            FLOOR_TOP + 40.0 + H.y,
            "Hizalama y'ye dokunmamalı"
        );
    }

    #[test]
    fn test_ladder_state_does_not_snap_x_into_a_wall() {
        // Sol komşu sütunda engel (x -24..-8): x = 5'te kutu (x -7.8..17.8) boş,
        // sütun merkezinde (x -12.8..12.8) engele girer.
        let obstacles: [(&str, fn(&mut App, f32, f32), bool); 2] = [
            ("duvar", spawn_wall, false),
            ("platform", spawn_platform, true),
        ];
        for (name, spawn_tile, should_snap) in obstacles {
            let s = ladder_state_step(
                |app: &mut App| {
                    ladder_scene(app);
                    spawn_tile(app, LADDER_X - TILE, 4.0 * TILE);
                },
                Player {
                    on_ladder: true,
                    climb_dir: 1.0,
                    ..default()
                },
                at_feet(5.0, FLOOR_TOP + 40.0),
            );

            assert!(s.on_ladder, "{}: merdivende kalmalı", name);
            assert_eq!(s.vel, CLIMB_UP, "{}: tırmanma hızı yazılmalı", name);
            if should_snap {
                assert_eq!(s.pos.x, LADDER_X, "{} engel değildir: x hizalanmalı", name);
            } else {
                assert_eq!(
                    s.pos.x, 5.0,
                    "{}: sütun merkezi dolu, x'e dokunulmamalı",
                    name
                );
            }
        }
    }

    #[test]
    fn test_ladder_state_jump_off_without_up_held() {
        for dir in [0.0, -1.0] {
            let s = ladder_state_step(
                ladder_scene,
                Player {
                    on_ladder: true,
                    climb_dir: dir,
                    is_grounded: true,
                    jump_buffer: 0.15,
                    velocity: Vec2::new(96.0, 0.0),
                    ..default()
                },
                at_feet(LADDER_X, FLOOR_TOP + 40.0),
            );

            assert!(
                !s.on_ladder,
                "climb_dir {}: yukarı basılı değilken zıplama isteği merdivenden atlatmalı",
                dir
            );
            assert_eq!(
                s.vel,
                Vec2::new(96.0, Player::default().jump_power),
                "climb_dir {}: velocity.y = jump_power, velocity.x player_input'un yazdığı gibi kalmalı",
                dir
            );
            assert_eq!(s.jump_buffer, 0.0, "climb_dir {}: istek tüketilmeli", dir);
            assert!(!s.grounded, "climb_dir {}: atlayan oyuncu havadadır", dir);
        }
    }

    #[test]
    fn test_ladder_state_jump_request_is_swallowed_while_up_is_held() {
        let s = ladder_state_step(
            ladder_scene,
            Player {
                on_ladder: true,
                climb_dir: 1.0,
                jump_buffer: 0.15,
                ..default()
            },
            at_feet(LADDER_X, FLOOR_TOP + 40.0),
        );

        assert!(s.on_ladder, "Yukarı basılıyken zıplama isteği atlatmamalı");
        assert_eq!(
            s.jump_buffer, 0.0,
            "İstek yutulmalı: yoksa W bırakılınca oyuncu kendiliğinden atlar"
        );
        assert_eq!(s.vel, CLIMB_UP, "Tırmanmaya devam etmeli");
    }

    #[test]
    fn test_ladder_state_drop_request_lets_go() {
        let s = ladder_state_step(
            ladder_scene,
            Player {
                on_ladder: true,
                climb_dir: -1.0,
                drop_through_timer: DROP_THROUGH_TIME,
                velocity: Vec2::new(96.0, -LADDER_CLIMB_SPEED),
                ..default()
            },
            at_feet(LADDER_X, FLOOR_TOP + 40.0),
        );

        assert!(!s.on_ladder, "Aşağı + zıplama merdiveni bıraktırmalı");
        assert_eq!(
            s.vel,
            Vec2::new(96.0, 0.0),
            "Bırakınca velocity.y = 0 (tırmanma hızı taşınmaz), velocity.x aynen kalır"
        );
        assert_eq!(
            s.drop_timer, DROP_THROUGH_TIME,
            "Sayaca player_ladder dokunmaz: onu player_gravity_and_jump azaltır"
        );
    }

    #[test]
    fn test_ladder_state_drop_request_wins_over_jump_request() {
        let s = ladder_state_step(
            ladder_scene,
            Player {
                on_ladder: true,
                drop_through_timer: DROP_THROUGH_TIME,
                jump_buffer: 0.1,
                velocity: Vec2::new(0.0, LADDER_CLIMB_SPEED),
                ..default()
            },
            at_feet(LADDER_X, FLOOR_TOP + 40.0),
        );

        assert!(!s.on_ladder);
        assert_eq!(
            s.vel.y, 0.0,
            "Bırakma (B1) atlamadan (B2) önce bakılır: oyuncu zıplamamalı"
        );
    }

    #[test]
    fn test_ladder_state_losing_the_ladder_ends_climbing() {
        // (ad, konum)
        let cases = [
            ("merdivenin yanında", at_feet(40.0, FLOOR_TOP + 40.0)),
            ("merdivenin üstünde", at_feet(LADDER_X, LADDER_TOP + 0.01)),
        ];
        for (name, pos) in cases {
            let s = ladder_state_step(
                ladder_scene,
                Player {
                    on_ladder: true,
                    climb_dir: 1.0,
                    velocity: Vec2::new(96.0, LADDER_CLIMB_SPEED),
                    ..default()
                },
                pos,
            );

            assert!(!s.on_ladder, "{}: merdivene değmeyen oyuncu merdivende kalamaz", name);
            assert_eq!(
                s.vel,
                Vec2::new(96.0, 0.0),
                "{}: velocity.y = 0 (yoksa tırmanma hızıyla hoplar), velocity.x aynen kalır",
                name
            );
            assert!(!s.grounded, "{}: is_grounded'a dokunulmamalı", name);
            assert_eq!(s.pos, pos, "{}: konuma dokunulmamalı", name);
        }
    }

    #[test]
    fn test_ladder_state_reaching_the_floor_while_climbing_down_ends_grounded() {
        let pos = at_feet(LADDER_X, FLOOR_TOP + 0.01);
        let down = ladder_state_step(
            ladder_scene,
            Player {
                on_ladder: true,
                climb_dir: -1.0,
                is_grounded: true,
                velocity: Vec2::new(96.0, -LADDER_CLIMB_SPEED),
                ..default()
            },
            pos,
        );
        assert!(!down.on_ladder, "Aşağı inerken zemine varınca tırmanış bitmeli");
        assert!(down.grounded, "Oyuncu yerde kalmalı");
        assert_eq!(
            down.vel,
            Vec2::new(96.0, 0.0),
            "velocity.y = 0, velocity.x aynen kalır (yürüyerek ayrılır)"
        );

        // Aşağı basılı değilse yerdeki oyuncu merdivende kalır.
        for (dir, expected) in [(0.0, Vec2::ZERO), (1.0, CLIMB_UP)] {
            let s = ladder_state_step(
                ladder_scene,
                Player {
                    on_ladder: true,
                    climb_dir: dir,
                    is_grounded: true,
                    ..default()
                },
                pos,
            );
            assert!(
                s.on_ladder,
                "climb_dir {}: aşağı basılı değilken zemin tırmanışı bitirmez",
                dir
            );
            assert_eq!(s.vel, expected, "climb_dir {}: tırmanma hızı yazılmalı", dir);
        }
    }

    #[test]
    fn test_ladder_state_reaching_the_top_ends_standing_on_top() {
        // Ayaklar tepenin 1 px altında: bu adımda (1.5 px) tepeye varılır.
        let s = ladder_state_step(
            ladder_scene,
            Player {
                on_ladder: true,
                climb_dir: 1.0,
                velocity: Vec2::new(96.0, LADDER_CLIMB_SPEED),
                ..default()
            },
            at_feet(LADDER_X, LADDER_TOP - 1.0),
        );

        assert!(!s.on_ladder, "Tepeye varınca tırmanış bitmeli");
        assert!(s.grounded, "Oyuncu tepede ayakta durmalı (is_grounded)");
        assert!(
            (s.feet - LADDER_TOP).abs() < 1e-3,
            "Ayaklar tam tepeye oturmalı: beklenen {}, çıkan {}",
            LADDER_TOP,
            s.feet
        );
        assert_eq!(
            s.vel,
            Vec2::new(96.0, 0.0),
            "velocity.y = 0, velocity.x aynen kalır"
        );
    }

    #[test]
    fn test_ladder_state_top_is_not_reached_early_or_without_up() {
        // Tepeye bir adımdan (1.5 px) uzak: tırmanmaya devam.
        let far = ladder_state_step(
            ladder_scene,
            Player {
                on_ladder: true,
                climb_dir: 1.0,
                ..default()
            },
            at_feet(LADDER_X, LADDER_TOP - 2.0),
        );
        assert!(far.on_ladder, "Tepeye 2 px var: bu adımda varılmaz");
        assert_eq!(far.vel, CLIMB_UP);
        assert!(
            (far.feet - (LADDER_TOP - 2.0)).abs() < 1e-3,
            "Konuma dokunulmamalı"
        );

        // Tepenin dibinde ama yukarı basılı değil: merdivende kalır.
        for dir in [0.0, -1.0] {
            let s = ladder_state_step(
                ladder_scene,
                Player {
                    on_ladder: true,
                    climb_dir: dir,
                    ..default()
                },
                at_feet(LADDER_X, LADDER_TOP - 1.0),
            );
            assert!(
                s.on_ladder,
                "climb_dir {}: yukarı basılı değilken tepeye çıkılmaz",
                dir
            );
            assert!(!s.grounded, "climb_dir {}: is_grounded'a dokunulmamalı", dir);
            assert!(
                (s.feet - (LADDER_TOP - 1.0)).abs() < 1e-3,
                "climb_dir {}: konuma dokunulmamalı",
                dir
            );
        }
    }

    #[test]
    fn test_ladder_state_top_uses_the_players_own_half_size() {
        let half = Vec2::new(8.0, 20.0);
        let s = ladder_state_step(
            ladder_scene,
            Player {
                on_ladder: true,
                climb_dir: 1.0,
                half_size: half,
                ..default()
            },
            Vec2::new(LADDER_X, LADDER_TOP - 1.0 + half.y),
        );

        assert!(!s.on_ladder && s.grounded, "Tepeye varılmalı");
        assert!(
            (s.pos.y - (LADDER_TOP + half.y)).abs() < 1e-3,
            "Merkez y = tepe + oyuncunun kendi half_size.y'si olmalı: beklenen {}, çıkan {}",
            LADDER_TOP + half.y,
            s.pos.y
        );
    }

    // ---- Korumalar: mevcut sistemler tek başına

    #[test]
    fn test_ladder_guard_gravity_leaves_climbing_player_alone() {
        let run = |on_ladder: bool, grounded: bool| {
            let mut app = App::new();
            let mut time = Time::<Fixed>::default();
            time.advance_by(std::time::Duration::from_secs_f32(FIXED_DT));
            app.insert_resource(time);
            app.add_systems(Update, player_gravity_and_jump);
            let player = app
                .world_mut()
                .spawn((
                    Player {
                        on_ladder,
                        is_grounded: grounded,
                        velocity: CLIMB_UP,
                        jump_buffer: 0.1,
                        drop_through_timer: 0.1,
                        ..default()
                    },
                    Transform::default(),
                ))
                .id();
            app.update();
            ladder_sample(&app, player)
        };

        let control = run(false, false);
        assert!(
            control.vel.y < LADDER_CLIMB_SPEED,
            "Kontrol: merdivende olmayan oyuncuya yerçekimi işler"
        );

        for grounded in [false, true] {
            let s = run(true, grounded);
            assert_eq!(
                s.vel, CLIMB_UP,
                "Merdivende (yerde: {}) yerçekimi de zıplama da hızı değiştirmemeli",
                grounded
            );
            assert_eq!(
                s.grounded, grounded,
                "Merdivende is_grounded'a dokunulmamalı"
            );
        }
    }

    // Yalnızca player_physics_sweep: oyuncu `feet` hizasında, verilen durumla `steps` adım koşar.
    fn ladder_sweep_run(
        scene: impl Fn(&mut App),
        state: Player,
        feet: f32,
        steps: usize,
    ) -> LadderSample {
        let mut app = physics_app();
        scene(&mut app);
        let pos = at_feet(LADDER_X, feet);
        let player = app
            .world_mut()
            .spawn((
                state,
                Transform::from_xyz(pos.x, pos.y, 0.0),
                GlobalTransform::default(),
            ))
            .id();
        for _ in 0..steps {
            app.update();
        }
        ladder_sample(&app, player)
    }

    // 5 karoluk platform sırası, üst kenar y = 72.
    fn platform_row_scene(app: &mut App) {
        for col in -2..=2 {
            spawn_platform(app, col as f32 * TILE, 4.0 * TILE);
        }
    }

    // Tek başına merdiven sütunu, 1..=4: tepe y = 72.
    const SHORT_LADDER_TOP: f32 = 4.0 * TILE + TILE / 2.0;
    fn short_ladder_scene(app: &mut App) {
        spawn_ladder_column(app, LADDER_X, 1, 4);
    }

    #[test]
    fn test_ladder_guard_platform_climbing_player_passes_through_platforms() {
        let falling = |on_ladder: bool| Player {
            on_ladder,
            velocity: CLIMB_DOWN,
            ..default()
        };

        let control = ladder_sweep_run(platform_row_scene, falling(false), 80.0, 20);
        assert!(
            control.grounded && (control.feet - CROSS_PLATFORM_TOP).abs() < 0.05,
            "Kontrol: tırmanmayan oyuncu platformda durur, ayak y = {}",
            control.feet
        );

        let s = ladder_sweep_run(platform_row_scene, falling(true), 80.0, 20);
        assert!(
            (s.feet - (80.0 - 20.0 * CLIMB_STEP)).abs() < 1e-3,
            "Merdivendeki oyuncu platformun içinden inmeli: beklenen ayak y = {}, çıkan {}",
            80.0 - 20.0 * CLIMB_STEP,
            s.feet
        );
        assert!(!s.grounded, "Platform merdivendeki oyuncuya zemin olmamalı");
    }

    #[test]
    fn test_ladder_guard_platform_idle_climbing_player_is_not_grounded_by_platform() {
        let idle = |on_ladder: bool| Player {
            on_ladder,
            ..default()
        };

        let control = ladder_sweep_run(platform_row_scene, idle(false), CROSS_PLATFORM_TOP, 1);
        assert!(
            control.grounded,
            "Kontrol: tırmanmayan oyuncu platformun üstünde yerdedir"
        );

        let s = ladder_sweep_run(platform_row_scene, idle(true), CROSS_PLATFORM_TOP, 1);
        assert!(
            !s.grounded,
            "Merdivende asılı duran oyuncu platform hizasında 'yerde' sayılmamalı (zemin kontrolü de filtrelenmeli)"
        );
    }

    #[test]
    fn test_ladder_guard_platform_non_climbing_player_lands_on_ladder_top() {
        let s = ladder_sweep_run(
            short_ladder_scene,
            Player {
                velocity: CLIMB_DOWN,
                ..default()
            },
            SHORT_LADDER_TOP + 8.0,
            20,
        );

        assert!(s.grounded, "Tırmanmayan oyuncu merdivenin tepesine basmalı");
        assert!(
            (s.feet - SHORT_LADDER_TOP).abs() < 0.05,
            "Ayaklar tepede (y = {}) durmalı, çıkan {}",
            SHORT_LADDER_TOP,
            s.feet
        );
    }

    #[test]
    fn test_ladder_guard_platform_player_standing_on_ladder_top_stays_grounded() {
        let s = ladder_sweep_run(
            short_ladder_scene,
            Player::default(),
            SHORT_LADDER_TOP + 0.01,
            1,
        );

        assert!(
            s.grounded,
            "Tepede duran (hızı 0) oyuncu yerde sayılmalı: zemin kontrolü tepeleri de görmeli"
        );
    }

    #[test]
    fn test_ladder_guard_platform_only_the_top_tile_is_solid() {
        // Ayaklar tepenin 12 px altında, merdivenin içinde: alttaki karolar tutmamalı.
        let s = ladder_sweep_run(
            short_ladder_scene,
            Player {
                velocity: CLIMB_DOWN,
                ..default()
            },
            SHORT_LADDER_TOP - 12.0,
            20,
        );

        assert!(
            (s.feet - (SHORT_LADDER_TOP - 12.0 - 20.0 * CLIMB_STEP)).abs() < 1e-3,
            "Yalnızca tepe karosu platformdur; alt karolar oyuncuyu durdurmamalı, ayak y = {}",
            s.feet
        );
    }

    #[test]
    fn test_ladder_guard_platform_climbing_player_passes_through_ladder_top() {
        let s = ladder_sweep_run(
            short_ladder_scene,
            Player {
                on_ladder: true,
                velocity: CLIMB_DOWN,
                ..default()
            },
            SHORT_LADDER_TOP + 0.01,
            20,
        );

        assert!(
            (s.feet - (SHORT_LADDER_TOP + 0.01 - 20.0 * CLIMB_STEP)).abs() < 1e-3,
            "Merdivendeki oyuncu tepe karosunun içinden inebilmeli, ayak y = {}",
            s.feet
        );
    }

    #[test]
    fn test_ladder_guard_platform_drop_request_falls_through_ladder_top() {
        let s = ladder_sweep_run(
            short_ladder_scene,
            Player {
                drop_through_timer: DROP_THROUGH_TIME,
                velocity: CLIMB_DOWN,
                ..default()
            },
            SHORT_LADDER_TOP + 0.01,
            20,
        );

        assert!(
            s.feet < SHORT_LADDER_TOP - 20.0,
            "İnme sayacı sürerken tepe karosu da görünmemeli, ayak y = {}",
            s.feet
        );
    }

    #[test]
    fn test_ladder_guard_platform_walls_still_stop_a_climbing_player() {
        // Zemin duvarı (üst kenar y = 8) ve tavan duvarı (alt kenar y = 120).
        let scene = |app: &mut App| {
            spawn_floor(app, -2, 2, 0.0);
            spawn_floor(app, -2, 2, 8.0 * TILE);
        };
        let ceiling_bottom = 8.0 * TILE - TILE / 2.0;

        let down = ladder_sweep_run(
            scene,
            Player {
                on_ladder: true,
                velocity: CLIMB_DOWN,
                ..default()
            },
            FLOOR_TOP + 10.0,
            20,
        );
        assert!(
            down.grounded && (down.feet - FLOOR_TOP).abs() < 0.05,
            "Merdivendeki oyuncu duvar zeminde durmalı, ayak y = {}",
            down.feet
        );

        let up = ladder_sweep_run(
            scene,
            Player {
                on_ladder: true,
                velocity: CLIMB_UP,
                ..default()
            },
            ceiling_bottom - 2.0 * H.y - 10.0,
            20,
        );
        let head = up.feet + 2.0 * H.y;
        assert!(
            (head - ceiling_bottom).abs() < 0.05,
            "Merdivendeki oyuncu duvar tavana çarpmalı: kafa y = {}, tavan {}",
            head,
            ceiling_bottom
        );
    }

    #[test]
    fn test_ladder_guard_roll_does_not_start_on_ladder() {
        // Merdivenin dibinde, ayakları yerde: is_grounded true olsa da roll başlamamalı.
        let run = |on_ladder: bool| {
            let mut app = roll_only_app();
            let player = app
                .world_mut()
                .spawn((
                    Player {
                        on_ladder,
                        is_grounded: true,
                        roll_buffer: ROLL_BUFFER_TIME,
                        ..default()
                    },
                    Transform::from_xyz(0.0, FLOOR_TOP + H.y, 0.0),
                    GlobalTransform::default(),
                ))
                .id();
            app.update();
            let pos = app.world().get::<Transform>(player).unwrap().translation;
            let state = app.world().get::<Player>(player).unwrap();
            (
                state.roll.is_some(),
                state.half_size,
                pos.y,
                state.roll_buffer,
            )
        };

        let (control, ..) = run(false);
        assert!(control, "Kontrol: merdivende olmayan oyuncu yuvarlanır");

        let (rolling, half, y, buffer) = run(true);
        assert!(!rolling, "Merdivendeyken roll başlamamalı");
        assert_eq!(half, H, "Kutu küçülmemeli");
        assert_eq!(y, FLOOR_TOP + H.y, "Konuma dokunulmamalı");
        assert!(
            buffer > 0.0,
            "Bekleyen istek silinmez, kendi süresinde söner (kalan {})",
            buffer
        );
    }

    #[test]
    fn test_ladder_guard_ledge_does_not_grab_on_ladder() {
        // 6 tile'lık bloğun yanında, ayakları zeminden 4.5 tile yukarıda, bloğa doğru basıyor.
        let run = |on_ladder: bool| {
            let mut app = App::new();
            let mut time = Time::<Fixed>::default();
            time.advance_by(std::time::Duration::from_secs_f32(FIXED_DT));
            app.insert_resource(time);
            app.add_systems(Update, player_ledge_climb);
            spawn_floor(&mut app, -8, 12, 0.0);
            spawn_block(&mut app, 6, spawn_wall);
            let player = app
                .world_mut()
                .spawn((
                    Player {
                        on_ladder,
                        move_dir: 1.0,
                        ..default()
                    },
                    Transform::from_xyz(
                        BLOCK_LEFT - H.x - 0.5,
                        FLOOR_TOP + 4.5 * TILE + H.y,
                        0.0,
                    ),
                    GlobalTransform::default(),
                ))
                .id();
            app.update();
            app.world()
                .get::<Player>(player)
                .unwrap()
                .ledge_climb
                .is_some()
        };

        assert!(
            run(false),
            "Kontrol: merdivende olmayan oyuncu bu konumda kenara tutunur"
        );
        assert!(!run(true), "Merdivendeyken kenara tutunma başlamamalı");
    }

    // ---- Gerçek PlayerPlugin: zincir sırası ve bütün mekanik

    // Gerçek PlayerPlugin zinciri. Oyuncu, MovementWorld taşıyan dünya entity'sinin
    // çocuğu olmalı (players_adopted_by_world geçsin): spawn_climber bunu kurar.
    fn ladder_plugin_app() -> (App, Entity) {
        let mut app = App::new();
        let mut time = Time::<Fixed>::default();
        time.advance_by(std::time::Duration::from_secs_f32(FIXED_DT));
        app.insert_resource(time);
        app.insert_resource(ButtonInput::<KeyCode>::default());
        app.add_plugins(PlayerPlugin);
        let world = app
            .world_mut()
            .spawn((Transform::default(), MovementWorld))
            .id();
        (app, world)
    }

    // Standart sahnede (zemin + 1..=8 merdiven) gerçek zincir.
    fn ladder_plugin_scene() -> (App, Entity) {
        let (mut app, world) = ladder_plugin_app();
        ladder_scene(&mut app);
        (app, world)
    }

    // Oyuncu ayakları `feet` hizasında, verilen durumla doğar.
    fn spawn_climber(app: &mut App, world: Entity, state: Player, x: f32, feet: f32) -> Entity {
        let y = feet + state.half_size.y;
        app.world_mut()
            .spawn((
                state,
                Transform::from_xyz(x, y, 0.0),
                GlobalTransform::default(),
                ChildOf(world),
            ))
            .id()
    }

    // Zeminde ayakta duran oyuncu.
    fn standing() -> Player {
        Player {
            is_grounded: true,
            ..default()
        }
    }

    // Merdivende asılı oyuncu.
    fn climbing() -> Player {
        Player {
            on_ladder: true,
            ..default()
        }
    }

    // Bir FixedUpdate adımı; InputPlugin'in yaptığı gibi just_pressed'i adım sonunda temizler.
    fn ladder_step(app: &mut App, player: Entity) -> LadderSample {
        app.world_mut().run_schedule(FixedUpdate);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        ladder_sample(app, player)
    }

    fn ladder_run(app: &mut App, player: Entity, steps: usize) -> Vec<LadderSample> {
        (0..steps).map(|_| ladder_step(app, player)).collect()
    }

    #[test]
    fn test_ladder_plugin_grab_with_w_clears_the_jump_request() {
        // W hem zıplama isteği hem climb_dir yazar. Zincir doğruysa tutunma isteği siler:
        // oyuncu zıplamaz, 3 adımda 3 tırmanma adımı kadar yükselir ve sütuna hizalanır.
        for up in [KeyCode::KeyW, KeyCode::ArrowUp] {
            let (mut app, world) = ladder_plugin_scene();
            let player = spawn_climber(&mut app, world, standing(), 3.0, FLOOR_TOP);
            press(&mut app, up);

            let s = *ladder_run(&mut app, player, 3).last().unwrap();

            assert!(
                s.on_ladder,
                "{:?}: player_ladder zincire player_input'tan sonra eklenmeli (tutunma hiç başlamadı)",
                up
            );
            assert!(
                (s.feet - (FLOOR_TOP + 3.0 * CLIMB_STEP)).abs() < 1e-3,
                "{:?}: oyuncu zıplamamalı, 3 adımda {:.3} px tırmanmalı; ayak y beklenen {:.3}, çıkan {:.3}",
                up,
                3.0 * CLIMB_STEP,
                FLOOR_TOP + 3.0 * CLIMB_STEP,
                s.feet
            );
            assert_eq!(s.vel, CLIMB_UP, "{:?}: hız tırmanma hızı olmalı", up);
            assert_eq!(s.pos.x, LADDER_X, "{:?}: oyuncu sütuna hizalanmalı", up);
            assert_eq!(s.jump_buffer, 0.0, "{:?}: zıplama isteği silinmiş olmalı", up);
        }
    }

    #[test]
    fn test_ladder_plugin_ladder_beats_roll_requested_on_the_same_step() {
        // Sıra yanlışsa (ladder, roll'dan sonra) yerdeki oyuncu önce yuvarlanır ve tutunamaz.
        let (mut app, world) = ladder_plugin_scene();
        let player = spawn_climber(&mut app, world, standing(), 0.0, FLOOR_TOP);
        press(&mut app, KeyCode::KeyW);
        press(&mut app, KeyCode::ShiftLeft);

        let samples = ladder_run(&mut app, player, 30);
        let s = samples[2];

        assert!(
            s.on_ladder,
            "player_ladder, player_roll'dan önce koşmalı: aynı adımda istenen roll tutunmayı engelledi"
        );
        assert!(
            samples.iter().all(|s| !s.rolling),
            "Merdivendeyken roll başlamamalı (bekleyen istek sönene kadar da)"
        );
        assert!(
            (s.feet - (FLOOR_TOP + 3.0 * CLIMB_STEP)).abs() < 1e-3,
            "Tutunma + roll aynı adımda: 3 adımda {:.3} px tırmanılmalı, ayak y = {:.3}",
            3.0 * CLIMB_STEP,
            s.feet
        );
    }

    #[test]
    fn test_ladder_plugin_no_gravity_while_hanging() {
        let (mut app, world) = ladder_plugin_scene();
        let start = FLOOR_TOP + 40.0;
        let player = spawn_climber(&mut app, world, climbing(), 2.0, start);

        let samples = ladder_run(&mut app, player, 60);

        for (i, s) in samples.iter().enumerate() {
            assert!(s.on_ladder, "Adım {}: tuş yokken merdivende asılı kalmalı", i);
            assert!(
                (s.feet - start).abs() < 1e-4,
                "Adım {}: merdivende yerçekimi işlememeli, ayak y beklenen {}, çıkan {}",
                i,
                start,
                s.feet
            );
            assert_eq!(s.vel, Vec2::ZERO, "Adım {}: hız sıfır olmalı", i);
        }
        assert_eq!(
            samples.last().unwrap().pos.x,
            LADDER_X,
            "Oyuncu sütuna hizalanmış olmalı"
        );
    }

    #[test]
    fn test_ladder_plugin_grabs_ladder_mid_air_when_up_is_held() {
        let (mut app, world) = ladder_plugin_scene();
        let start = FLOOR_TOP + 60.0;
        let player = spawn_climber(
            &mut app,
            world,
            Player {
                velocity: Vec2::new(0.0, -200.0),
                ..default()
            },
            0.0,
            start,
        );
        press(&mut app, KeyCode::KeyW);

        let samples = ladder_run(&mut app, player, 4);

        assert!(samples[0].on_ladder, "Düşerken yukarı basılıysa ilk adımda tutunmalı");
        assert!(
            (samples[3].feet - (start + 4.0 * CLIMB_STEP)).abs() < 1e-3,
            "Düşüş hızı silinmeli ve tırmanış başlamalı: ayak y beklenen {:.3}, çıkan {:.3}",
            start + 4.0 * CLIMB_STEP,
            samples[3].feet
        );
    }

    #[test]
    fn test_ladder_plugin_climbs_to_the_top_and_stands_there() {
        let (mut app, world) = ladder_plugin_scene();
        let player = spawn_climber(&mut app, world, standing(), 0.0, FLOOR_TOP);
        press(&mut app, KeyCode::KeyW);

        // 8 tile = 128 px, adım başına 1.5 px: ~86 adım. Sonra W basılı 60 adım daha.
        let samples = ladder_run(&mut app, player, 150);
        let climb_steps = samples.iter().filter(|s| s.on_ladder).count();
        let highest = samples.iter().map(|s| s.feet).fold(f32::MIN, f32::max);

        assert!(
            (80..=90).contains(&climb_steps),
            "8 tile'lık merdiven ~86 adımda tırmanılmalı, çıkan {}",
            climb_steps
        );
        assert!(
            highest < LADDER_TOP + 0.05,
            "Oyuncu tepenin üstüne hoplamamalı: en yüksek ayak y = {}, tepe {}",
            highest,
            LADDER_TOP
        );
        for (i, s) in samples.iter().enumerate().skip(climb_steps) {
            assert!(
                !s.on_ladder && s.grounded,
                "Adım {}: tepeye varan oyuncu W basılıyken de tepede ayakta durmalı (yeniden tutunmamalı, düşmemeli)",
                i
            );
            assert!(
                (s.feet - LADDER_TOP).abs() < 0.05,
                "Adım {}: ayaklar tepede (y = {}) olmalı, çıkan {}",
                i,
                LADDER_TOP,
                s.feet
            );
        }
    }

    #[test]
    fn test_ladder_plugin_top_out_is_clean_from_every_start_height() {
        // Başlangıç yüksekliği 0.037 px adımlarla 3 px boyunca taranır (bir tırmanma adımı
        // 1.5 px): ayaklar tepeye hangi uzaklıktan yaklaşırsa yaklaşsın oyuncu merdiveni
        // TEK seferde bırakmalı, yeniden tutunmamalı ve tepenin üstüne hoplamamalı.
        for k in 0..82 {
            let start = FLOOR_TOP + 60.0 + k as f32 * 0.037;
            let (mut app, world) = ladder_plugin_scene();
            let player = spawn_climber(&mut app, world, climbing(), 0.0, start);
            press(&mut app, KeyCode::KeyW);

            let samples = ladder_run(&mut app, player, 90);
            let mut on = true;
            let mut releases = 0;
            let mut regrabs = 0;
            for s in &samples {
                if on && !s.on_ladder {
                    releases += 1;
                }
                if !on && s.on_ladder {
                    regrabs += 1;
                }
                on = s.on_ladder;
            }
            let highest = samples.iter().map(|s| s.feet).fold(f32::MIN, f32::max);
            let last = *samples.last().unwrap();

            assert_eq!(
                (releases, regrabs),
                (1, 0),
                "Başlangıç ayak y = {:.3}: merdiven tam bir kez bırakılmalı, yeniden tutunulmamalı (bırakma {}, yeniden tutunma {})",
                start,
                releases,
                regrabs
            );
            assert!(
                highest < LADDER_TOP + 0.05,
                "Başlangıç ayak y = {:.3}: oyuncu tepenin üstüne hoplamamalı, en yüksek ayak y = {:.3}, tepe {}",
                start,
                highest,
                LADDER_TOP
            );
            assert!(
                last.grounded && (last.feet - LADDER_TOP).abs() < 0.05,
                "Başlangıç ayak y = {:.3}: oyuncu tepede ayakta durmalı, ayak y = {:.3}",
                start,
                last.feet
            );
        }
    }

    #[test]
    fn test_ladder_state_top_is_reached_before_the_contact_dead_zone() {
        // Ayaklar tepenin 1.55 px altında: bir adım (1.5 px) onları tepenin 0.05 px altına,
        // find_ladder'ın temas görmediği banda (CONTACT_SKIN) sokardı. Tepeye şimdi çıkılmalı.
        let s = ladder_state_step(
            ladder_scene,
            Player {
                on_ladder: true,
                climb_dir: 1.0,
                ..default()
            },
            at_feet(LADDER_X, LADDER_TOP - CLIMB_STEP - 0.05),
        );

        assert!(
            !s.on_ladder && s.grounded,
            "Bir adım sonra temas kaybolacaksa tepeye bu adımda çıkılmalı"
        );
        assert!(
            (s.feet - LADDER_TOP).abs() < 1e-3,
            "Ayaklar tepeye oturmalı: beklenen {}, çıkan {}",
            LADDER_TOP,
            s.feet
        );
    }

    #[test]
    fn test_ladder_plugin_standing_on_ladder_top_and_jumping_with_w() {
        let (mut app, world) = ladder_plugin_scene();
        let player = spawn_climber(&mut app, world, Player::default(), 4.0, LADDER_TOP + 20.0);

        // Tuşsuz düşen oyuncu tepeye basar ve orada kalır.
        let samples = ladder_run(&mut app, player, 60);
        assert!(
            samples.iter().all(|s| !s.on_ladder),
            "Tuşa basmayan oyuncu merdivene tutunmamalı"
        );
        let landed = *samples.last().unwrap();
        assert!(
            landed.grounded && (landed.feet - LADDER_TOP).abs() < 0.05,
            "Tırmanmayan oyuncu merdivenin tepesinde durmalı: ayak y = {}, tepe {}",
            landed.feet,
            LADDER_TOP
        );
        assert_eq!(landed.pos.x, 4.0, "Tepede duran oyuncu sütuna çekilmemeli");

        // Tepede W zıplatır: gövde merdivene değmediği için tutunma yok.
        press(&mut app, KeyCode::KeyW);
        let jumped = ladder_step(&mut app, player);
        assert!(
            !jumped.on_ladder && jumped.vel.y > 0.5 * Player::default().jump_power,
            "Merdivenin tepesinde W zıplatmalı (tutundurmamalı): velocity.y = {}",
            jumped.vel.y
        );
    }

    #[test]
    fn test_ladder_plugin_climbs_down_from_top_through_platforms_to_the_floor() {
        // Merdiven 4. satırdaki platform sırasının içinden geçiyor.
        let (mut app, world) = ladder_plugin_app();
        ladder_scene_with_platform_row(&mut app);
        let player = spawn_climber(&mut app, world, standing(), 0.0, LADDER_TOP + 0.01);
        press(&mut app, KeyCode::KeyS);

        let samples = ladder_run(&mut app, player, 150);
        let climb_steps = samples.iter().filter(|s| s.on_ladder).count();
        let last = *samples.last().unwrap();

        assert!(
            samples[0].on_ladder,
            "Tepede dururken aşağı basınca merdivene girmeli"
        );
        assert!(
            (80..=90).contains(&climb_steps),
            "Oyuncu 8 tile'ı tırmanarak inmeli (~86 adım; platformda ya da tepede takılmamalı, düşmemeli), çıkan {}",
            climb_steps
        );
        assert!(
            !last.on_ladder && last.grounded,
            "Zemine varınca tırmanış bitmeli ve oyuncu yerde olmalı"
        );
        assert!(
            (last.feet - FLOOR_TOP).abs() < 0.05,
            "Oyuncu zemine (y = {}) inmeli, ayak y = {}",
            FLOOR_TOP,
            last.feet
        );
    }

    #[test]
    fn test_ladder_plugin_jump_off_with_space() {
        let (mut app, world) = ladder_plugin_scene();
        let start = FLOOR_TOP + 40.0;
        let player = spawn_climber(&mut app, world, climbing(), 0.0, start);
        ladder_run(&mut app, player, 3);
        press(&mut app, KeyCode::KeyD);
        press(&mut app, KeyCode::Space);

        let first = ladder_step(&mut app, player);
        let jump_power = Player::default().jump_power;
        let gravity = jump_gravity(JUMP_HEIGHT, JUMP_TIME_TO_APEX);
        let expected_vy = jump_power - gravity * FIXED_DT;

        assert!(!first.on_ladder, "Space (yukarı basılı değilken) merdivenden atlatmalı");
        assert!(
            (first.vel.y - expected_vy).abs() < 1e-2,
            "Atlama normal zıplama gibi başlamalı (yerçekimi aynı adımda işler): velocity.y beklenen {:.3}, çıkan {:.3}",
            expected_vy,
            first.vel.y
        );
        assert!(
            (first.feet - (start + expected_vy * FIXED_DT)).abs() < 1e-2,
            "player_ladder, player_gravity_and_jump'tan önce koşmalı: ayak y beklenen {:.3}, çıkan {:.3}",
            start + expected_vy * FIXED_DT,
            first.feet
        );
        assert!(first.pos.x > 0.0, "Yön tuşu basılıysa atlarken yatay hareket etmeli");

        let rest = ladder_run(&mut app, player, 20);
        assert!(
            rest.iter().all(|s| !s.on_ladder),
            "Yukarı basılı değilken atlayan oyuncu yeniden tutunmamalı"
        );
    }

    #[test]
    fn test_ladder_plugin_space_while_holding_up_keeps_climbing() {
        let (mut app, world) = ladder_plugin_scene();
        let start = FLOOR_TOP + 20.0;
        let player = spawn_climber(&mut app, world, climbing(), 0.0, start);
        press(&mut app, KeyCode::KeyW);
        ladder_run(&mut app, player, 3);
        press(&mut app, KeyCode::Space);
        let samples = ladder_run(&mut app, player, 3);
        // W bırakılınca yutulmuş istek geri gelmemeli.
        release(&mut app, KeyCode::KeyW);
        let after = ladder_run(&mut app, player, 20);

        assert!(
            samples.iter().chain(after.iter()).all(|s| s.on_ladder),
            "Yukarı basılıyken Space atlatmamalı; W bırakılınca da oyuncu merdivende kalmalı"
        );
        assert!(
            (samples[2].feet - (start + 6.0 * CLIMB_STEP)).abs() < 1e-3,
            "Tırmanış kesintisiz sürmeli: ayak y beklenen {:.3}, çıkan {:.3}",
            start + 6.0 * CLIMB_STEP,
            samples[2].feet
        );
    }

    #[test]
    fn test_ladder_plugin_down_plus_jump_lets_go_and_falls_to_the_floor() {
        let (mut app, world) = ladder_plugin_scene();
        let player = spawn_climber(&mut app, world, climbing(), 0.0, FLOOR_TOP + 80.0);
        press(&mut app, KeyCode::KeyS);
        let before = ladder_run(&mut app, player, 3);
        assert!(
            before.iter().all(|s| s.on_ladder),
            "Aşağı basılıyken oyuncu merdivenden iniyor olmalı"
        );
        press(&mut app, KeyCode::Space);

        // S basılı kalıyor: bırakılan oyuncu düşerken yeniden tutunmamalı.
        let samples = ladder_run(&mut app, player, 60);
        let last = *samples.last().unwrap();

        assert!(
            samples.iter().all(|s| !s.on_ladder),
            "Aşağı + zıplama merdiveni bıraktırmalı; aşağı tuşu basılı kalsa da yeniden tutunmamalı"
        );
        assert!(
            samples[0].vel.y < 0.0 && samples[0].vel.y > -LADDER_CLIMB_SPEED,
            "Bırakılan oyuncu tırmanma hızıyla değil yerçekimiyle düşmeye başlamalı: velocity.y = {}",
            samples[0].vel.y
        );
        assert!(
            last.grounded && (last.feet - FLOOR_TOP).abs() < 0.05,
            "Oyuncu zemine düşmeli, ayak y = {}",
            last.feet
        );
    }

    #[test]
    fn test_ladder_plugin_falls_when_the_ladder_ends_above_the_floor() {
        // Merdiven 6..=10: alt kenarı y = 88, zeminden 5 tile yukarıda.
        let (mut app, world) = ladder_plugin_app();
        spawn_floor(&mut app, -10, 10, 0.0);
        spawn_ladder_column(&mut app, LADDER_X, 6, 10);
        let player = spawn_climber(&mut app, world, climbing(), 0.0, 100.0);
        press(&mut app, KeyCode::KeyS);

        let samples = ladder_run(&mut app, player, 150);
        let climb_steps = samples.iter().filter(|s| s.on_ladder).count();
        let last = *samples.last().unwrap();

        // Kafa (ayak + 60.8) merdivenin altına (y = 88) inene kadar: ~73 px, ~49 adım.
        assert!(
            (44..=54).contains(&climb_steps),
            "Oyuncu merdivenin alt ucuna kadar tırmanarak inmeli (~49 adım), çıkan {}",
            climb_steps
        );
        assert!(
            samples.iter().skip(climb_steps).all(|s| !s.on_ladder),
            "Merdiven bitince oyuncu düşmeli ve yeniden tutunmamalı"
        );
        assert!(
            last.grounded && (last.feet - FLOOR_TOP).abs() < 0.05,
            "Oyuncu zemine düşmeli, ayak y = {}",
            last.feet
        );
    }

    #[test]
    fn test_ladder_plugin_wall_collision_stays_on_while_climbing() {
        // Merdivenin iki yanında, 6. satırda duvar: 1 karoluk boşluktan 1.6 karoluk oyuncu geçemez.
        let (mut app, world) = ladder_plugin_scene();
        spawn_wall(&mut app, LADDER_X - TILE, 6.0 * TILE);
        spawn_wall(&mut app, LADDER_X + TILE, 6.0 * TILE);
        let ceiling_bottom = 6.0 * TILE - TILE / 2.0;
        let player = spawn_climber(&mut app, world, standing(), 0.0, FLOOR_TOP);
        press(&mut app, KeyCode::KeyW);

        let last = *ladder_run(&mut app, player, 120).last().unwrap();
        let head = last.feet + 2.0 * H.y;

        assert!(last.on_ladder, "Tavana dayanan oyuncu merdivende kalmalı");
        assert!(
            (head - ceiling_bottom).abs() < 0.05,
            "Tırmanırken duvar çarpışması açık kalmalı: kafa y = {}, duvarın altı {}",
            head,
            ceiling_bottom
        );
    }

    #[test]
    fn test_ladder_plugin_walking_past_a_ladder_does_not_grab_or_slow_down() {
        // Yalnız yön tuşu, sonra yön + aşağı: zeminde merdivenin önünden geçmek.
        for extra in [None, Some(KeyCode::KeyS)] {
            let (mut app, world) = ladder_plugin_scene();
            let player = spawn_climber(&mut app, world, standing(), -40.0, FLOOR_TOP);
            press(&mut app, KeyCode::KeyD);
            if let Some(key) = extra {
                press(&mut app, key);
            }

            let samples = ladder_run(&mut app, player, 60);
            let last = *samples.last().unwrap();

            assert!(
                samples.iter().all(|s| !s.on_ladder),
                "Ek tuş {:?}: yukarı basmadan merdivenin önünden geçen oyuncu tutunmamalı",
                extra
            );
            assert!(
                (last.pos.x - (-40.0 + 60.0 * CLIMB_STEP)).abs() < 1e-2,
                "Ek tuş {:?}: oyuncu yürüme hızını korumalı, x beklenen {}, çıkan {}",
                extra,
                -40.0 + 60.0 * CLIMB_STEP,
                last.pos.x
            );
        }
    }

    #[test]
    fn test_ladder_plugin_no_roll_while_climbing() {
        // Merdivenin dibinde asılı, ayakları yerde: is_grounded true olsa da roll başlamamalı.
        let (mut app, world) = ladder_plugin_scene();
        let player = spawn_climber(
            &mut app,
            world,
            Player {
                on_ladder: true,
                is_grounded: true,
                ..default()
            },
            0.0,
            FLOOR_TOP + 0.01,
        );
        press(&mut app, KeyCode::ShiftLeft);

        let samples = ladder_run(&mut app, player, 20);

        assert!(
            samples.iter().all(|s| !s.rolling),
            "Merdivendeyken roll başlamamalı"
        );
        assert!(
            samples.iter().all(|s| s.on_ladder),
            "Roll tuşu merdiveni bıraktırmamalı"
        );
    }

    #[test]
    fn test_ladder_plugin_no_ledge_grab_while_climbing() {
        // Sağ komşu sütunda 1..=5 satırlarında duvar (üst kenar y = 88). Oyuncu duvara
        // dayalı (ön yüzü 0.1 px geride), ayakları üst kenarın 28 px altında, D basılı.
        let run = |on_ladder: bool| {
            let (mut app, world) = ladder_plugin_scene();
            for row in 1..=5 {
                spawn_wall(&mut app, LADDER_X + TILE, row as f32 * TILE);
            }
            let player = spawn_climber(
                &mut app,
                world,
                Player {
                    on_ladder,
                    ..default()
                },
                LADDER_X + TILE / 2.0 - H.x - 0.1,
                60.0,
            );
            press(&mut app, KeyCode::KeyD);
            ladder_run(&mut app, player, 10)
        };

        assert!(
            run(false).iter().any(|s| s.ledge),
            "Kontrol: merdivende olmayan oyuncu bu duvarın kenarına tutunur"
        );
        let samples = run(true);
        assert!(
            samples.iter().all(|s| !s.ledge),
            "Merdivendeyken kenara tutunma başlamamalı"
        );
        assert!(
            samples.iter().all(|s| s.on_ladder),
            "Yön tuşu merdiveni bıraktırmamalı"
        );
    }

    // Layer'ın çocuğu olan (henüz evlat edinilmemiş) oyuncuda fizik beklemeli.
    #[test]
    fn test_spawn_physics_waits_until_player_is_adopted_by_world() {
        let mut gated = App::new();
        let mut time = Time::<Fixed>::default();
        time.advance_by(std::time::Duration::from_secs_f32(FIXED_DT));
        gated.insert_resource(time);
        gated.add_systems(
            Update,
            (player_gravity_and_jump, player_physics_sweep)
                .chain()
                .run_if(players_adopted_by_world),
        );

        let layer = gated.world_mut().spawn(Transform::default()).id();
        let world = gated
            .world_mut()
            .spawn((Transform::default(), MovementWorld))
            .id();
        let player = gated
            .world_mut()
            .spawn((
                Player::default(),
                Transform::from_xyz(0.0, 100.0, 0.0),
                GlobalTransform::default(),
                ChildOf(layer),
            ))
            .id();

        gated.update();
        gated.update();
        let y = gated
            .world()
            .get::<Transform>(player)
            .unwrap()
            .translation
            .y;
        assert_eq!(y, 100.0, "Evlat edinilmeden önce oyuncu düşmemeli");

        gated.world_mut().entity_mut(player).insert(ChildOf(world));
        gated.update();
        let y = gated
            .world()
            .get::<Transform>(player)
            .unwrap()
            .translation
            .y;
        assert!(
            y < 100.0,
            "Evlat edinildikten sonra yerçekimi çalışmalı, y = {}",
            y
        );
    }

    #[test]
    fn test_physics_two_steps_without_propagation_do_not_penetrate_wall() {
        let mut app = physics_app();
        // Duvar sol kenarı x = 18. Oyuncu sağ kenarı x = 16 -> 2 px boşluk.
        spawn_wall(&mut app, 26.0, 0.0);

        let player = app
            .world_mut()
            .spawn((
                Player {
                    velocity: Vec2::new(96.0, 0.0),
                    half_size: Vec2::new(16.0, 32.0),
                    ..default()
                }, // adım başı 1.5 px
                Transform::from_xyz(0.0, 0.0, 0.0),
                GlobalTransform::from_xyz(0.0, 0.0, 0.0),
            ))
            .id();

        app.update(); // 1. adım: 1.5 px ilerler
        app.update(); // 2. adım: kalan 0.5 px'te duvara dayanır

        let x = app.world().get::<Transform>(player).unwrap().translation.x;
        let vel = app.world().get::<Player>(player).unwrap().velocity;

        assert!(x > 1.5, "İkinci adım da ilerlemeli, x = {}", x);
        assert!(
            x + 16.0 <= 18.0,
            "Oyuncu duvarın içine girdi: sağ kenar = {}",
            x + 16.0
        );
        assert_eq!(vel.x, 0.0, "Duvara dayanınca yatay hız sıfırlanmalı");
    }

    #[test]
    fn test_physics_uses_transform_when_global_transform_is_stale() {
        let mut app = physics_app();
        // Zemin üst kenarı y = 8. Oyuncu alt kenarı y = 9 -> 1 px boşluk.
        spawn_wall(&mut app, 0.0, 0.0);

        let player = app
            .world_mut()
            .spawn((
                Player {
                    velocity: Vec2::new(0.0, -96.0),
                    half_size: Vec2::new(16.0, 32.0),
                    ..default()
                },
                Transform::from_xyz(0.0, 41.0, 0.0),
                // Bayat: fizik buna bakarsa zemini hiç görmez.
                GlobalTransform::from_xyz(0.0, 500.0, 0.0),
            ))
            .id();

        app.update();

        let y = app.world().get::<Transform>(player).unwrap().translation.y;
        let state = app.world().get::<Player>(player).unwrap();

        assert!(
            state.is_grounded,
            "Oyuncu Transform'daki konumuna göre zemine inmeli"
        );
        assert_eq!(state.velocity.y, 0.0, "İnişte dikey hız sıfırlanmalı");
        assert!(
            (y - 40.0).abs() < 0.05,
            "Oyuncu zeminin üstünde durmalı (y ~ 40), y = {}",
            y
        );
    }

    #[test]
    fn test_sweep_wall_collision_stops_fall() {
        let pos = Vec2::new(0.0, 50.0);
        let half_size = Vec2::new(16.0, 32.0);
        let delta = Vec2::new(0.0, -50.0); // Falling down fast

        let wall = Rect::from_center_size(Vec2::new(0.0, -16.0), Vec2::new(16.0, 16.0));
        let get_walls = || std::iter::once(wall);
        let get_platforms = || std::iter::empty::<Rect>();

        let (new_pos, new_vel, is_grounded) =
            sweep_aabb(pos, delta, half_size, 1.0, &get_walls, &get_platforms);

        assert!(
            is_grounded,
            "Player should be grounded upon hitting wall from above."
        );
        assert_eq!(new_vel.y, 0.0, "Velocity should reset to 0.");
        assert!(new_pos.y >= 24.0, "Player should be pushed above the wall.");
    }

    #[test]
    fn test_ceiling_collision() {
        let pos = Vec2::new(0.0, 0.0);
        let half_size = Vec2::new(16.0, 32.0);
        let delta = Vec2::new(0.0, 50.0); // Jumping up fast

        let wall = Rect::from_center_size(Vec2::new(0.0, 48.0), Vec2::new(16.0, 16.0));
        let get_walls = || std::iter::once(wall);

        let (new_pos, new_vel, is_grounded) =
            sweep_aabb(pos, delta, half_size, 1.0, &get_walls, || {
                std::iter::empty::<Rect>()
            });

        assert!(
            !is_grounded,
            "Player should not be grounded when hitting a ceiling."
        );
        assert_eq!(
            new_vel.y, 0.0,
            "Velocity should reset to 0 on ceiling impact."
        );
        assert!(
            new_pos.y <= 8.0,
            "Player should be positioned right below the ceiling."
        );
    }

    #[test]
    fn test_platform_one_way_pass_through_and_land() {
        let pos = Vec2::new(0.0, -50.0);
        let half_size = Vec2::new(16.0, 32.0);
        let platform = Rect::from_center_size(Vec2::new(0.0, 0.0), Vec2::new(16.0, 16.0));

        // Zıplarken (dy > 0)
        let dy_up = Vec2::new(0.0, 100.0);
        let (_new_pos, new_vel, is_grounded) = sweep_aabb(
            pos,
            dy_up,
            half_size,
            1.0,
            || std::iter::empty::<Rect>(),
            || std::iter::once(platform),
        );
        assert!(!is_grounded, "Should not land while going up.");
        assert_eq!(new_vel.y, 100.0, "Velocity should remain intact.");

        // Yukarıdan aşağı düşerken
        let pos_high = Vec2::new(0.0, 50.0);
        let dy_down = Vec2::new(0.0, -50.0);

        let (_new_pos_down, new_vel_down, is_grounded_down) = sweep_aabb(
            pos_high,
            dy_down,
            half_size,
            1.0,
            || std::iter::empty::<Rect>(),
            || std::iter::once(platform),
        );
        assert!(is_grounded_down, "Player should land on the platform.");
        assert_eq!(new_vel_down.y, 0.0, "Velocity should stop on platform.");
    }

    #[test]
    fn test_resolve_overlap_pushes_player_up_when_partially_inside_floor() {
        let half_size = Vec2::new(16.0, 32.0);
        // Floor at center (0, 0), size (32, 16) -> top of floor is at y = 8.0
        let floor = Rect::from_center_size(Vec2::new(0.0, 0.0), Vec2::new(32.0, 16.0));
        // Player penetrated 4 pixels into floor: bottom at 4.0 instead of 8.0 -> pos.y = 4.0 + 32.0 = 36.0
        let pos = Vec2::new(0.0, 36.0);

        let (resolved_pos, pushed_up) = resolve_overlaps(pos, half_size, std::iter::once(floor));

        assert!(pushed_up, "Should be pushed up and marked as grounded");
        assert!(
            (resolved_pos.y - 40.0).abs() < 1e-4,
            "Player y should be pushed up to 40.0, got {}",
            resolved_pos.y
        );
        assert!(
            (resolved_pos.x - 0.0).abs() < 1e-4,
            "Player x should remain unchanged, got {}",
            resolved_pos.x
        );
    }

    #[test]
    fn test_resolve_overlap_pushes_player_horizontally_when_partially_inside_wall() {
        let half_size = Vec2::new(16.0, 32.0);
        // Wall at center (21, 40), size (16, 64) -> left edge at x = 13.0
        let wall = Rect::from_center_size(Vec2::new(21.0, 40.0), Vec2::new(16.0, 64.0));
        // Player center at (0, 40) -> right edge at x = 16.0 (3 pixels penetrated into wall)
        // Overlap X = 3.0, Overlap Y = 64.0 -> minimum overlap axis is X
        let pos = Vec2::new(0.0, 40.0);

        let (resolved_pos, pushed_up) = resolve_overlaps(pos, half_size, std::iter::once(wall));

        assert!(
            !pushed_up,
            "Should not be pushed up when resolving horizontal wall overlap"
        );
        assert!(
            (resolved_pos.x - (-3.0)).abs() < 1e-4,
            "Player x should be pushed left to -3.0, got {}",
            resolved_pos.x
        );
        assert!(
            (resolved_pos.y - 40.0).abs() < 1e-4,
            "Player y should remain unchanged, got {}",
            resolved_pos.y
        );
    }

    #[test]
    fn test_resolve_overlap_no_change_when_not_colliding() {
        let half_size = Vec2::new(16.0, 32.0);
        let floor = Rect::from_center_size(Vec2::new(0.0, 0.0), Vec2::new(32.0, 16.0));
        // Player positioned well above the floor
        let pos = Vec2::new(0.0, 50.0);

        let (resolved_pos, pushed_up) = resolve_overlaps(pos, half_size, std::iter::once(floor));

        assert!(!pushed_up, "Should not be pushed up when not colliding");
        assert_eq!(
            resolved_pos, pos,
            "Position should not change when not colliding"
        );

        // Also test when walls iterator is empty
        let (empty_pos, empty_pushed) =
            resolve_overlaps(pos, half_size, std::iter::empty::<Rect>());
        assert!(!empty_pushed, "Should not be pushed up when no walls");
        assert_eq!(empty_pos, pos, "Position should not change when no walls");
    }

    // ---- Platformdan inme + kenara tutunma: gerçek PlayerPlugin zinciri
    //
    // Mevcut test_drop_* testleri player_ledge_climb zincirde değilken, test_ledge_* testleri
    // inme olmadan koşar. Bu testler ikisini birlikte, gerçek PlayerPlugin zincirinde
    // (player_input -> ... -> player_physics_sweep -> player_ledge_climb) koşturur.
    // Ortak ön ek: test_drop_ledge_ (cargo test test_drop_ledge_)

    // Platform sırası x = -3..=3 karo (7 karo): kenarlar x = -56 ve x = 56. Altında duvar zemin.
    const DROP_LEDGE_PLATFORM_EDGE: f32 = 3.5 * TILE;

    fn drop_ledge_scene() -> (App, Entity) {
        let (mut app, world) = ladder_plugin_app();
        spawn_floor(&mut app, -20, 20, 0.0);
        for col in -3..=3 {
            spawn_platform(&mut app, col as f32 * TILE, PLATFORM_Y);
        }
        (app, world)
    }

    // Durgun halden `height` px düşmenin süresi (sn).
    fn drop_ledge_fall_time(height: f32) -> f32 {
        (2.0 * height / jump_gravity(JUMP_HEIGHT, JUMP_TIME_TO_APEX)).sqrt()
    }

    // İnme süresi + `height` px düşüş, iki kat payla (adım). Oyuncu bu sürede iniş yapmış olmalı.
    fn drop_ledge_steps(height: f32) -> usize {
        (2.0 * (DROP_THROUGH_TIME + drop_ledge_fall_time(height)) / FIXED_DT).ceil() as usize
    }

    // Oyuncu platformda ayakta, `keys` (yön + aşağı) basılı; Space aynı adımda basılır
    // (inme isteği). `steps` adım koşturur, her adımın örneğini döndürür.
    fn drop_ledge_run(
        app: &mut App,
        world: Entity,
        x: f32,
        keys: [KeyCode; 2],
        steps: usize,
    ) -> Vec<LadderSample> {
        let player = spawn_climber(app, world, standing(), x, PLATFORM_TOP);
        for key in keys {
            press(app, key);
        }
        press(app, KeyCode::Space);
        ladder_run(app, player, steps)
    }

    // Gidilen yöndeki platform kenarına `distance` px kala başlangıç x'i.
    fn drop_ledge_start_x(dir: f32, distance: f32) -> f32 {
        dir * (DROP_LEDGE_PLATFORM_EDGE - distance)
    }

    // Kenara yakın ve uzak, karo sınırında ve karo ortasında başlangıçlar (kenara kalan px).
    const DROP_LEDGE_DISTANCES: [f32; 8] = [3.0, 9.5, 20.0, 31.7, 56.0, 77.3, 96.0, 108.0];

    // Hiçbir adımda tutunma başlamamalı. Başlarsa adım numarası ve o adımdaki ayak y'si mesajda.
    fn assert_drop_ledge_never_grabs(samples: &[LadderSample], what: &str) {
        let grab = samples.iter().position(|s| s.ledge);
        assert!(
            grab.is_none(),
            "{}: tutunma {}. adımda başladı, ayak y = {:.2}",
            what,
            grab.map_or(0, |step| step + 1),
            grab.map_or(0.0, |step| samples[step].feet)
        );
    }

    // Yön tuşu basılıyken inme isteği: oyuncu hiçbir adımda tutunmamalı ve zemine inmeli.
    fn assert_drop_ledge_descends(dir_key: KeyCode, down_key: KeyCode, dir: f32) {
        let steps = drop_ledge_steps(PLATFORM_TOP - FLOOR_TOP);
        for distance in DROP_LEDGE_DISTANCES {
            let x = drop_ledge_start_x(dir, distance);
            let (mut app, world) = drop_ledge_scene();
            let samples = drop_ledge_run(&mut app, world, x, [dir_key, down_key], steps);

            assert_drop_ledge_never_grabs(
                &samples,
                &format!(
                    "{:?} + {:?} basılıyken inme isteği kenara tutunmayla iptal edildi: başlangıç x {:.1} (kenara {:.1} px)",
                    dir_key, down_key, x, distance
                ),
            );
            let last = samples.last().unwrap();
            assert!(
                last.grounded && (last.feet - FLOOR_TOP).abs() < 0.1,
                "{:?} + {:?} basılıyken inme isteği oyuncuyu platformun altındaki zemine indirmeli: başlangıç x {:.1}, son ayak y {:.2} (zemin {}, platform {}), yerde {}",
                dir_key,
                down_key,
                x,
                last.feet,
                FLOOR_TOP,
                PLATFORM_TOP,
                last.grounded
            );
        }
    }

    #[test]
    fn test_drop_ledge_right_held_drops_through_platform_to_floor() {
        assert_drop_ledge_descends(KeyCode::KeyD, KeyCode::KeyS, 1.0);
    }

    #[test]
    fn test_drop_ledge_left_held_drops_through_platform_to_floor() {
        assert_drop_ledge_descends(KeyCode::KeyA, KeyCode::KeyS, -1.0);
    }

    #[test]
    fn test_drop_ledge_arrow_keys_drop_through_platform_to_floor() {
        // Aynı kural ok tuşlarıyla (yön oku + aşağı ok + Space).
        assert_drop_ledge_descends(KeyCode::ArrowRight, KeyCode::ArrowDown, 1.0);
        assert_drop_ledge_descends(KeyCode::ArrowLeft, KeyCode::ArrowDown, -1.0);
    }

    #[test]
    fn test_drop_ledge_direction_held_lands_on_lower_platform() {
        // 5 tile aşağıda ikinci platform sırası (üst kenar y = 88): oyuncu ona inmeli,
        // ilk platforma geri çıkmamalı. Alt sıra geniş: yürüyen oyuncu inerken kenardan taşmasın.
        let lower_top = PLATFORM_TOP - 5.0 * TILE;
        let steps = drop_ledge_steps(5.0 * TILE);
        for (key, dir) in [(KeyCode::KeyD, 1.0), (KeyCode::KeyA, -1.0)] {
            for distance in [9.5, 31.7, 77.3] {
                let x = drop_ledge_start_x(dir, distance);
                let (mut app, world) = drop_ledge_scene();
                for col in -10..=10 {
                    spawn_platform(&mut app, col as f32 * TILE, PLATFORM_Y - 5.0 * TILE);
                }
                let samples = drop_ledge_run(&mut app, world, x, [key, KeyCode::KeyS], steps);

                assert_drop_ledge_never_grabs(
                    &samples,
                    &format!(
                        "{:?} basılıyken inme isteği kenara tutunmayla iptal edildi (alt platform sahnesi, başlangıç x {:.1})",
                        key, x
                    ),
                );
                let last = samples.last().unwrap();
                assert!(
                    last.grounded && (last.feet - lower_top).abs() < 0.1,
                    "{:?} basılıyken oyuncu alt platforma inmeli (y ~ {}), başlangıç x {:.1}, son ayak y {:.2}",
                    key,
                    lower_top,
                    x,
                    last.feet
                );
            }
        }
    }

    // ---- Kontroller: bunlar düzeltmeden önce de, sonra da yeşil olmalı.

    #[test]
    fn test_drop_ledge_control_without_direction_drops_to_floor() {
        // Yön tuşu yokken inme bugün de çalışıyor: kural tutunmayı değil,
        // yalnız inme isteğini ilgilendirir.
        let steps = drop_ledge_steps(PLATFORM_TOP - FLOOR_TOP);
        let (mut app, world) = drop_ledge_scene();
        let player = spawn_climber(&mut app, world, standing(), 8.0, PLATFORM_TOP);
        press(&mut app, KeyCode::KeyS);
        press(&mut app, KeyCode::Space);
        let samples = ladder_run(&mut app, player, steps);

        assert!(samples.iter().all(|s| !s.ledge), "Yön yokken tutunma başlamamalı");
        let last = samples.last().unwrap();
        assert!(
            last.grounded && (last.feet - FLOOR_TOP).abs() < 0.1,
            "Yön tuşu yokken oyuncu zemine inmeli, son ayak y {:.2}",
            last.feet
        );
    }

    // Aynı yön tuşu, inme isteği yok: 5 tile yükseklikteki platform sırasının kenarına zıplayan
    // oyuncu hâlâ tutunur. Sahne test_ledge_platform_edge_is_climbed ile aynı; gerçek zincir ve
    // gerçek tuşlarla (D + Space).
    fn drop_ledge_jump_scene(drop_through_timer: f32) -> (App, Entity, Entity) {
        let (mut app, world) = ladder_plugin_app();
        spawn_floor(&mut app, -8, 12, 0.0);
        for col in 0..4 {
            spawn_platform(
                &mut app,
                BLOCK_LEFT + TILE / 2.0 + col as f32 * TILE,
                5.0 * TILE,
            );
        }
        let state = Player {
            is_grounded: true,
            drop_through_timer,
            ..default()
        };
        let player = spawn_climber(&mut app, world, state, BESIDE_BLOCK - 24.0, FLOOR_TOP);
        (app, world, player)
    }

    // Tutunma bitince ilk örnek: oyuncu platformun üstünde ayakta olmalı.
    fn assert_drop_ledge_climb_ends_on_platform(samples: &[LadderSample], what: &str) {
        let climb_end = samples.iter().rposition(|s| s.ledge);
        assert!(
            climb_end.is_some(),
            "{}: platform kenarına tutunma çalışmaya devam etmeli",
            what
        );
        let after = samples[climb_end.unwrap() + 1];
        assert!(
            after.grounded && (after.feet - (5.0 * TILE + FLOOR_TOP)).abs() < 0.1,
            "{}: tutunan oyuncu platformun üstünde ayakta olmalı, ayak y {:.2}",
            what,
            after.feet
        );
    }

    #[test]
    fn test_drop_ledge_control_jump_with_direction_still_grabs_platform_edge() {
        let (mut app, _world, player) = drop_ledge_jump_scene(0.0);
        press(&mut app, KeyCode::KeyD);
        press(&mut app, KeyCode::Space);
        let samples = ladder_run(&mut app, player, 150);

        assert_drop_ledge_climb_ends_on_platform(&samples, "Yön tuşu basılı, inme isteği yok");
    }

    #[test]
    fn test_drop_ledge_control_expired_drop_request_does_not_block_the_grab() {
        // Biten inme isteğinin sayacı sıfırda durmaz: son adımda azalıp eksiye geçer ve öyle kalır
        // (player_gravity_and_jump yalnız pozitif sayacı azaltır). Bu artık "istek yok" demektir.
        let residue = DROP_THROUGH_TIME - (DROP_THROUGH_TIME / FIXED_DT).ceil() * FIXED_DT;
        assert!(residue < 0.0, "Kurulum: biten sayaç eksiye geçer");
        let (mut app, _world, player) = drop_ledge_jump_scene(residue);
        press(&mut app, KeyCode::KeyD);
        press(&mut app, KeyCode::Space);
        let samples = ladder_run(&mut app, player, 150);

        assert_drop_ledge_climb_ends_on_platform(&samples, "Biten inme isteğinin artığı eksi sayaç");
    }

    #[test]
    fn test_drop_ledge_grab_works_again_after_the_drop() {
        // İnen oyuncu (yön basılı) zemine varır, S'yi bırakıp zıplar: önündeki 6 tile'lık
        // duvarın kenarına tutunabilmeli. Tutunma inmeden sonra kalıcı olarak kapanmamalı.
        for (key, dir) in [(KeyCode::KeyD, 1.0), (KeyCode::KeyA, -1.0)] {
            let (mut app, world) = drop_ledge_scene();
            for col in 13..=16 {
                for row in 1..=6 {
                    spawn_wall(&mut app, dir * col as f32 * TILE, row as f32 * TILE);
                }
            }
            let player = spawn_climber(
                &mut app,
                world,
                standing(),
                drop_ledge_start_x(dir, 31.7),
                PLATFORM_TOP,
            );
            press(&mut app, key);
            press(&mut app, KeyCode::KeyS);
            press(&mut app, KeyCode::Space);

            // Zemine in ve duvara dayan.
            let wall_face = dir * (13.0 * TILE - TILE / 2.0);
            let limit = 2 * drop_ledge_steps(PLATFORM_TOP - FLOOR_TOP) + 200;
            let mut arrived = false;
            let mut step = 0;
            for _ in 0..limit {
                let s = ladder_step(&mut app, player);
                step += 1;
                assert!(
                    !s.ledge,
                    "{:?} basılıyken inme isteği kenara tutunmayla iptal edildi: tutunma {}. adımda başladı, ayak y = {:.2}",
                    key, step, s.feet
                );
                if s.grounded && (s.feet - FLOOR_TOP).abs() < 0.1 && (wall_face - s.pos.x).abs() <= H.x + 0.5 {
                    arrived = true;
                    break;
                }
            }
            assert!(arrived, "{:?}: oyuncu zemine inip duvara varamadı", key);

            // Aşağıyı bırak, zıpla.
            release(&mut app, KeyCode::KeyS);
            release(&mut app, KeyCode::Space);
            press(&mut app, KeyCode::Space);
            let samples = ladder_run(&mut app, player, 150);
            let climb_end = samples.iter().rposition(|s| s.ledge);
            assert!(
                climb_end.is_some(),
                "{:?}: inme bittikten sonra, zemine varıp zıplayan oyuncu duvar kenarına tutunabilmeli",
                key
            );
            let after = samples[climb_end.unwrap() + 1];
            assert!(
                after.grounded && (after.feet - (6.0 * TILE + FLOOR_TOP)).abs() < 0.1,
                "{:?}: tutunan oyuncu duvarın üstünde ayakta olmalı, ayak y {:.2}",
                key,
                after.feet
            );
        }
    }

    #[test]
    fn test_drop_ledge_control_climb_in_progress_finishes_despite_a_drop_request() {
        // Tırmanışın ortasında S + Space basılır: tırmanış ne donmalı ne kesilmeli, LEDGE_CLIMB_TIME
        // içinde platformun üstünde bitmeli. Bitişten SONRA ne olacağı bu testin konusu değil.
        let (mut app, _world, player) = drop_ledge_jump_scene(0.0);
        press(&mut app, KeyCode::KeyD);
        press(&mut app, KeyCode::Space);
        let mut started = false;
        for _ in 0..150 {
            if ladder_step(&mut app, player).ledge {
                started = true;
                break;
            }
        }
        assert!(started, "Kurulum: tutunma başlamalı");

        release(&mut app, KeyCode::Space);
        press(&mut app, KeyCode::KeyS);
        press(&mut app, KeyCode::Space);
        let climb_steps = (LEDGE_CLIMB_TIME / FIXED_DT).ceil() as usize;
        let samples = ladder_run(&mut app, player, climb_steps + 3);

        let end = samples.iter().find(|s| !s.ledge);
        assert!(
            end.is_some(),
            "Tırmanış sürerken basılan inme isteği tırmanışı dondurdu: {} adım boyunca tırmanış bitmedi",
            climb_steps + 3
        );
        let end = end.unwrap();
        assert!(
            end.grounded && (end.feet - (5.0 * TILE + FLOOR_TOP)).abs() < 0.1,
            "Tırmanış sürerken basılan inme isteği tırmanışı kesti: tırmanış bitince oyuncu platformun üstünde ayakta olmalı, ayak y {:.2}, yerde {}",
            end.feet,
            end.grounded
        );
    }

    // Havada, kenarın hemen yanında (göğüs hizası) duran ikinci oyuncunun sahnesi. `dropper`:
    // None = tek oyuncu; Some(true) = inme isteğiyle platformda duran bir oyuncu ÖNCE doğar
    // (sorguda önce gelir); Some(false) = SONRA doğar. Atlayan oyuncunun adım örneklerini döndürür.
    fn drop_ledge_hook_run(dropper: Option<bool>) -> Vec<LadderSample> {
        let (mut app, world) = ladder_plugin_app();
        spawn_floor(&mut app, -20, 20, 0.0);
        for col in -12..=-7 {
            spawn_platform(&mut app, col as f32 * TILE, PLATFORM_Y);
        }
        for col in 0..4 {
            spawn_platform(
                &mut app,
                BLOCK_LEFT + TILE / 2.0 + col as f32 * TILE,
                5.0 * TILE,
            );
        }
        // Girdiden gelmeyen istek: yalnız sayaç kurulu.
        let spawn_dropper = |app: &mut App| {
            let state = Player {
                is_grounded: true,
                drop_through_timer: DROP_THROUGH_TIME,
                ..default()
            };
            spawn_climber(app, world, state, -150.0, PLATFORM_TOP);
        };
        if dropper == Some(true) {
            spawn_dropper(&mut app);
        }
        let jumper = spawn_climber(
            &mut app,
            world,
            Player::default(),
            BESIDE_BLOCK,
            5.0 * TILE + FLOOR_TOP - TILE,
        );
        if dropper == Some(false) {
            spawn_dropper(&mut app);
        }
        press(&mut app, KeyCode::KeyD);
        ladder_run(&mut app, jumper, 150)
    }

    #[test]
    fn test_drop_ledge_dropping_player_does_not_stop_other_players_from_grabbing() {
        // Aynı döngüde iki oyuncu: biri inme isteğiyle platformda, öbürü inme isteği olmadan
        // platform kenarının yanında havada. İnen oyuncunun koruması öbürünün tutunmasını
        // engellememeli ve geciktirmemeli: tutunma, inen oyuncusuz sahneyle aynı adımda başlar.
        // İki doğuş sırası da denenir (sorgu sırası döngüde hangisinin önce işleneceğini belirler).
        let alone = drop_ledge_hook_run(None);
        let alone_grab = alone.iter().position(|s| s.ledge);
        assert!(alone_grab.is_some(), "Kurulum: yalnız başına oyuncu kenara tutunmalı");

        for (order, dropper) in [("inen oyuncu önce doğdu", true), ("inen oyuncu sonra doğdu", false)] {
            let samples = drop_ledge_hook_run(Some(dropper));
            let first_grab = samples.iter().position(|s| s.ledge);
            assert_eq!(
                first_grab, alone_grab,
                "{}: inme isteği olan oyuncu başka oyuncunun tutunmasını engelledi ya da geciktirdi (tutunma adımı: yalnızken {:?}, birlikteyken {:?})",
                order, alone_grab, first_grab
            );
            assert_drop_ledge_climb_ends_on_platform(
                &samples,
                &format!("{}: inme isteği olmayan ikinci oyuncu", order),
            );
        }
    }

    // ---- Tırmanışta ve merdivende sayaçlar
    //
    // Karar (b): kenara tırmanışta ve merdivende jump_buffer ile drop_through_timer işlemeye devam
    // eder. Basış, tampon süresi içinde biterse zıplatır / indirir; süre geçtiyse söner.
    // Ortak ön ek: test_frozen_timers_ (cargo test test_frozen_timers_)
    //
    // Kenara tırmanış gerçek PlayerPlugin zincirinde sınanır. Merdiven için zincirde gözlenebilir
    // bir hata yoktur (player_ladder, player_gravity_and_jump'tan önce koşar ve merdivendeki
    // oyuncunun iki sayacını da zaten sıfırlar ya da tüketir), bu yüzden merdiven yalnız
    // player_gravity_and_jump tek başına sınanır.

    // player_input'taki zıplama tamponu (jump_buffer = 0.15) gövdede literal olarak yazılı
    // ve sabiti yok. Burada sabite çevirmiyoruz: bu
    // testler üretim koduna dokunmaz ve literali değiştirmek bu parçanın işi değil. Tek yerde,
    // bu sabitte tutuluyor; literal değişirse yalnız burası güncellenir.
    const FROZEN_JUMP_BUFFER: f32 = 0.15;

    // Sınırdan en az bu kadar adım uzak basışlar sınanır: adım ve sayaç yuvarlaması sınırı
    // kaydırsa bile sonuç değişmesin.
    const FROZEN_SAFE_STEPS: f32 = 3.0;

    #[derive(Clone, Copy, Debug)]
    enum FrozenSpot {
        // 5 tile yükseklikte 4 tile'lık platform: kenarına zıplayıp tutunulur.
        PlatformEdge,
        // 6 tile'lık duvar bloğu: dibinden zıplayıp tutunulur.
        WallTop,
    }

    impl FrozenSpot {
        // Tırmanış bitince oyuncunun ayakta duracağı yüzeyin üst kenarı (ayak y).
        fn top(self) -> f32 {
            match self {
                FrozenSpot::PlatformEdge => 5.0 * TILE + FLOOR_TOP,
                FrozenSpot::WallTop => 6.0 * TILE + FLOOR_TOP,
            }
        }
    }

    fn frozen_scene(spot: FrozenSpot) -> (App, Entity) {
        let (mut app, world) = ladder_plugin_app();
        spawn_floor(&mut app, -8, 12, 0.0);
        let start_x = match spot {
            FrozenSpot::PlatformEdge => {
                for col in 0..4 {
                    spawn_platform(
                        &mut app,
                        BLOCK_LEFT + TILE / 2.0 + col as f32 * TILE,
                        5.0 * TILE,
                    );
                }
                BESIDE_BLOCK - 24.0
            }
            FrozenSpot::WallTop => {
                spawn_block(&mut app, 6, spawn_wall);
                BESIDE_BLOCK
            }
        };
        let player = spawn_climber(&mut app, world, standing(), start_x, FLOOR_TOP);
        (app, player)
    }

    // Tırmanışın sürdüğü adım sayısı.
    fn frozen_climb_steps() -> usize {
        (LEDGE_CLIMB_TIME / FIXED_DT).ceil() as usize
    }

    // Tırmanışın `j`. adımında (1 = tutunmadan sonraki ilk adım) yazılan isteğin sayacı, tırmanıştan
    // sonraki ilk adımda (karar adımı: oyuncu ayakta, zıplama / inme o adımda verilir) kaç kez
    // azalmış olur. Basış adımı ve karar adımı dahil. Tırmanış son adımında (j = climb_steps) 2.
    fn frozen_decrements_at_decision(j: usize) -> usize {
        frozen_climb_steps() + 2 - j
    }

    // `window` sürelik bir isteğin karar adımında kaç adım payla yaşadığı: pozitifse hâlâ canlı
    // (zıplatır / indirir), negatifse sönmüş.
    fn frozen_margin(window: f32, j: usize) -> f32 {
        window / FIXED_DT - frozen_decrements_at_decision(j) as f32
    }

    // Sınırdan uzak, kesin sönmüş basışlar (tırmanışın erken adımları).
    fn frozen_early_presses(window: f32) -> Vec<usize> {
        let early: Vec<usize> = (1..=frozen_climb_steps())
            .filter(|&j| frozen_margin(window, j) <= -FROZEN_SAFE_STEPS)
            .collect();
        assert!(!early.is_empty(), "Kurulum: sınırdan uzak erken basış kalmadı");
        early
    }

    // Sınırdan uzak, kesin canlı basışlar (tırmanışın son adımları).
    fn frozen_late_presses(window: f32) -> Vec<usize> {
        let late: Vec<usize> = (1..=frozen_climb_steps())
            .filter(|&j| frozen_margin(window, j) >= FROZEN_SAFE_STEPS)
            .collect();
        assert!(!late.is_empty(), "Kurulum: sınırdan uzak geç basış kalmadı");
        late
    }

    struct FrozenRun {
        spot: FrozenSpot,
        // Her adımdan sonraki örnek (samples[i] = i + 1. adım).
        samples: Vec<LadderSample>,
        // Adım numaraları 1'den başlar.
        grab: usize,  // tutunmanın başladığı adım
        press: usize, // isteğin yazıldığı adım
        end: usize,   // tırmanışın bittiği adım (ilk ledge = false örneği)
        j: usize,     // basışın tırmanıştaki sırası
    }

    impl FrozenRun {
        // Tırmanıştan sonra yüzeyin üstüne ilk çıkılan adım.
        fn jump_step(&self) -> Option<usize> {
            self.samples
                .iter()
                .enumerate()
                .skip(self.end)
                .find(|(_, s)| s.feet > self.spot.top() + 0.5)
                .map(|(i, _)| i + 1)
        }

        // Tırmanıştan sonra yüzeyin altına ilk inilen adım.
        fn drop_step(&self) -> Option<usize> {
            self.samples
                .iter()
                .enumerate()
                .skip(self.end)
                .find(|(_, s)| s.feet < self.spot.top() - 0.1)
                .map(|(i, _)| i + 1)
        }

        fn when(&self) -> String {
            format!(
                "{:?}: basış {}. adım (tırmanışın {}. adımı; tırmanış {}. adımda başladı, {}. adımda bitti)",
                self.spot, self.press, self.j, self.grab, self.end
            )
        }
    }

    // Oyuncu D + Space ile kenara zıplayıp tutunur; tutunma başlayınca tuşlar bırakılır. Tırmanışın
    // `j`. adımında yeni bir Space basışı (`down` ise S ile birlikte) yazılır. Tırmanış bittikten
    // sonra 30 adım daha koşulur. `j` = tırmanış adım sayısı + 1 ise basış tırmanıştan hemen sonra.
    fn frozen_run(spot: FrozenSpot, j: usize, down: bool) -> FrozenRun {
        let (mut app, player) = frozen_scene(spot);
        press(&mut app, KeyCode::KeyD);
        press(&mut app, KeyCode::Space);
        let mut samples: Vec<LadderSample> = Vec::new();
        while !samples.last().is_some_and(|s| s.ledge) {
            assert!(
                samples.len() < 150,
                "Kurulum: {:?}: oyuncu 150 adımda kenara tutunamadı",
                spot
            );
            samples.push(ladder_step(&mut app, player));
        }
        let grab = samples.len();
        release(&mut app, KeyCode::KeyD);
        release(&mut app, KeyCode::Space);
        for _ in 1..j {
            samples.push(ladder_step(&mut app, player));
        }
        assert_eq!(
            samples.last().unwrap().ledge,
            j <= frozen_climb_steps(),
            "Kurulum: {:?}: basıştan önceki adımda tırmanış beklenen durumda değil (j = {})",
            spot,
            j
        );
        let press_step = samples.len() + 1;
        if down {
            press(&mut app, KeyCode::KeyS);
        }
        press(&mut app, KeyCode::Space);
        for _ in 0..frozen_climb_steps() + 31 {
            samples.push(ladder_step(&mut app, player));
        }
        let end = samples
            .iter()
            .skip(grab)
            .position(|s| !s.ledge)
            .map(|i| i + grab + 1);
        assert!(end.is_some(), "{:?}: tırmanış hiç bitmedi (j = {})", spot, j);
        let end = end.unwrap();
        assert!(
            samples.len() >= end + 30,
            "Kurulum: tırmanıştan sonra en az 30 adım izlenmeli"
        );
        FrozenRun {
            spot,
            samples,
            grab,
            press: press_step,
            end,
            j,
        }
    }

    const FROZEN_SPOTS: [FrozenSpot; 2] = [FrozenSpot::PlatformEdge, FrozenSpot::WallTop];

    #[test]
    fn test_frozen_timers_ledge_early_jump_request_expires_before_the_climb_ends() {
        // Tırmanışın başında (bitişten tampon süresinden çok önce) basılan Space sönmeli:
        // tırmanış bitince oyuncu zıplamamalı.
        for spot in FROZEN_SPOTS {
            for j in frozen_early_presses(FROZEN_JUMP_BUFFER) {
                let run = frozen_run(spot, j, false);
                let jump = run.jump_step();
                assert!(
                    jump.is_none(),
                    "tırmanışta basılan zıplama tampon süresi geçtikten sonra ateşlendi: {}, zıplama {}. adım",
                    run.when(),
                    jump.unwrap_or(0)
                );
            }
        }
    }

    #[test]
    fn test_frozen_timers_ledge_early_drop_request_expires_before_the_climb_ends() {
        // Tırmanışın başında basılan S + Space sönmeli: tırmanış bitince oyuncu çıktığı
        // platformdan inmemeli, üstünde ayakta kalmalı.
        for j in frozen_early_presses(DROP_THROUGH_TIME) {
            let run = frozen_run(FrozenSpot::PlatformEdge, j, true);
            let fall = run.drop_step();
            assert!(
                fall.is_none(),
                "tırmanışta basılan inme isteği süresi geçtikten sonra uygulandı: oyuncu çıktığı platformdan indi: {}, inme {}. adım",
                run.when(),
                fall.unwrap_or(0)
            );
            let last = run.samples.last().unwrap();
            assert!(
                last.grounded && (last.feet - run.spot.top()).abs() < 0.1,
                "tırmanış bitince oyuncu platformun üstünde ayakta kalmalı: {}, son ayak y {:.2}, yerde {}",
                run.when(),
                last.feet,
                last.grounded
            );
        }
    }

    #[test]
    fn test_frozen_timers_control_ledge_late_jump_request_still_fires_at_the_climb_end() {
        // Karar (b)'nin öbür yüzü ("tırmanıştan zıplayarak çıkma"): tırmanışın son tampon
        // penceresinde basılan Space sönmemeli, tırmanış biter bitmez zıplatmalı. "Tırmanış
        // başlarken isteği sil" gibi bir çözüm bunu kırar.
        for spot in FROZEN_SPOTS {
            for j in frozen_late_presses(FROZEN_JUMP_BUFFER) {
                let run = frozen_run(spot, j, false);
                let jump = run.jump_step();
                assert!(
                    jump.is_some_and(|step| step <= run.end + 3),
                    "tırmanışın son tampon penceresinde basılan zıplama tırmanış bitince ateşlenmedi: {}, zıplama {:?}. adım",
                    run.when(),
                    jump
                );
            }
        }
    }

    #[test]
    fn test_frozen_timers_control_ledge_late_drop_request_still_drops_at_the_climb_end() {
        // Aynı kural inme isteği için (karar (b): drop_through_timer da işlemeye devam eder,
        // süre içinde biterse istek uygulanır). Tasarımda inme isteğinin geç basışı ayrıca yazılı
        // değil: bu, karar (b)'nin metninden çıkarılan yorumdur (açık seçim).
        for j in frozen_late_presses(DROP_THROUGH_TIME) {
            let run = frozen_run(FrozenSpot::PlatformEdge, j, true);
            let fall = run.drop_step();
            assert!(
                fall.is_some_and(|step| step <= run.end + 3),
                "tırmanışın son süre penceresinde basılan inme isteği tırmanış bitince uygulanmadı: {}, inme {:?}. adım",
                run.when(),
                fall
            );
        }
    }

    #[test]
    fn test_frozen_timers_control_press_right_after_the_climb_jumps_at_once() {
        // Tırmanış bittikten sonra basılan Space, kancadan sonraki normal yoldur: ayaktaki
        // oyuncu aynı adımda zıplar. Sayaç mantığına eklenen bir kanca bunu bozmamalı.
        for spot in FROZEN_SPOTS {
            let run = frozen_run(spot, frozen_climb_steps() + 1, false);
            assert_eq!(
                run.press,
                run.end + 1,
                "Kurulum: basış tırmanıştan sonraki ilk adımda olmalı"
            );
            assert_eq!(
                run.jump_step(),
                Some(run.end + 1),
                "tırmanış bittikten sonra basılan zıplama aynı adımda ateşlenmeli: {}",
                run.when()
            );
        }
    }

    #[test]
    fn test_frozen_timers_control_ledge_climb_still_ends_at_ledge_climb_time() {
        // Bekleyen istekler tırmanışı ne uzatmalı ne kesmeli: süre LEDGE_CLIMB_TIME, bitişte
        // oyuncu yüzeyin üstünde ayakta (zıplama ya da inme bir sonraki adımda başlar).
        let cases = [
            (FrozenSpot::PlatformEdge, 1, false),
            (FrozenSpot::PlatformEdge, 1, true),
            (FrozenSpot::PlatformEdge, frozen_climb_steps(), true),
            (FrozenSpot::WallTop, 1, false),
            (FrozenSpot::WallTop, frozen_climb_steps(), false),
        ];
        for (spot, j, down) in cases {
            let run = frozen_run(spot, j, down);
            assert_eq!(
                run.end - run.grab,
                frozen_climb_steps(),
                "tırmanış LEDGE_CLIMB_TIME ({} sn = {} adım) sürmeli (S: {}): {}",
                LEDGE_CLIMB_TIME,
                frozen_climb_steps(),
                down,
                run.when()
            );
            let at_end = run.samples[run.end - 1];
            assert!(
                at_end.grounded && (at_end.feet - spot.top()).abs() < 0.1,
                "tırmanış bitince oyuncu yüzeyin üstünde ayakta olmalı (S: {}): {}, ayak y {:.2}, yerde {}",
                down,
                run.when(),
                at_end.feet,
                at_end.grounded
            );
        }
    }

    #[test]
    fn test_frozen_timers_control_jump_buffer_counts_down_one_step_at_a_time_outside_a_climb() {
        // Tırmanışta olmayan oyuncunun sayacı bugünkü gibi adım başına bir kez azalır
        // (çift azaltma ya da hiç azaltmama tampon süresini bozar).
        let (mut app, world) = ladder_plugin_app();
        spawn_floor(&mut app, -8, 12, 0.0);
        let player = spawn_climber(&mut app, world, Player::default(), 0.0, FLOOR_TOP + 10.0 * TILE);
        press(&mut app, KeyCode::Space);
        let samples = ladder_run(&mut app, player, 8);
        for (i, s) in samples.iter().enumerate() {
            let expected = FROZEN_JUMP_BUFFER - (i + 1) as f32 * FIXED_DT;
            assert!(
                (s.jump_buffer - expected).abs() < 1e-5,
                "havadaki oyuncunun jump_buffer'ı adım başına bir azalmalı: {}. adımda beklenen {:.4}, çıkan {:.4}",
                i + 1,
                expected,
                s.jump_buffer
            );
        }
    }

    #[test]
    fn test_frozen_timers_control_drop_timer_counts_down_one_step_at_a_time_outside_a_climb() {
        let (mut app, world) = drop_ledge_scene();
        let player = spawn_climber(&mut app, world, standing(), 8.0, PLATFORM_TOP);
        press(&mut app, KeyCode::KeyS);
        press(&mut app, KeyCode::Space);
        let samples = ladder_run(&mut app, player, 6);
        for (i, s) in samples.iter().enumerate() {
            let expected = DROP_THROUGH_TIME - (i + 1) as f32 * FIXED_DT;
            assert!(
                (s.drop_timer - expected).abs() < 1e-5,
                "tırmanışta olmayan oyuncunun drop_through_timer'ı adım başına bir azalmalı: {}. adımda beklenen {:.4}, çıkan {:.4}",
                i + 1,
                expected,
                s.drop_timer
            );
        }
    }

    // Yalnız player_gravity_and_jump: oyuncu verilen durumla bir adım koşar.
    fn frozen_gravity_step(state: Player) -> LadderSample {
        let mut app = App::new();
        let mut time = Time::<Fixed>::default();
        time.advance_by(std::time::Duration::from_secs_f32(FIXED_DT));
        app.insert_resource(time);
        app.add_systems(Update, player_gravity_and_jump);
        let player = app.world_mut().spawn((state, Transform::default())).id();
        app.update();
        ladder_sample(&app, player)
    }

    #[test]
    fn test_frozen_timers_control_gravity_leaves_ledge_climbing_player_alone() {
        // Sayaçlar tırmanışta da işlese bile tırmanan oyuncuya yerçekimi ve zıplama işlemez:
        // konumu player_ledge_climb yönetir. Sayaçlar bu testin konusu değil.
        let state = |climbing: bool, grounded: bool| Player {
            ledge_climb: climbing.then_some(LedgeClimb {
                from: Vec2::ZERO,
                to: Vec2::new(0.0, TILE),
                elapsed: 0.0,
            }),
            is_grounded: grounded,
            velocity: Vec2::ZERO,
            jump_buffer: FROZEN_JUMP_BUFFER / 2.0,
            drop_through_timer: DROP_THROUGH_TIME / 2.0,
            ..default()
        };

        let control = frozen_gravity_step(state(false, false));
        assert!(
            control.vel.y < 0.0,
            "Kontrol: tırmanmayan oyuncuya yerçekimi işler"
        );

        for grounded in [false, true] {
            let s = frozen_gravity_step(state(true, grounded));
            assert_eq!(
                s.vel,
                Vec2::ZERO,
                "Tırmanırken (yerde: {}) yerçekimi de zıplama da hızı değiştirmemeli",
                grounded
            );
            assert_eq!(
                s.grounded, grounded,
                "Tırmanırken (yerde: {}) is_grounded'a dokunulmamalı",
                grounded
            );
        }
    }

    #[test]
    fn test_frozen_timers_ladder_counters_keep_running_in_the_gravity_system() {
        // Yalnız player_gravity_and_jump. Merdivendeki oyuncunun jump_buffer ve
        // drop_through_timer'ı da adım başına dt kadar azalmalı (karar (b)); tampon süresi dolunca
        // sönmeli. Yerçekimi, zıplama ve is_grounded'ın merdivende değişmemesi
        // test_ladder_guard_gravity_leaves_climbing_player_alone'da sınanır.
        // Gerçek zincirde bu hata görünmez: player_ladder, merdivendeki oyuncunun sayaçlarını
        // gravity'den önce sıfırlar ya da tüketir. Bu yüzden birim düzeyinde sabitlendi.
        for grounded in [false, true] {
            let mut app = App::new();
            let mut time = Time::<Fixed>::default();
            time.advance_by(std::time::Duration::from_secs_f32(FIXED_DT));
            app.insert_resource(time);
            app.add_systems(Update, player_gravity_and_jump);
            let player = app
                .world_mut()
                .spawn((
                    Player {
                        on_ladder: true,
                        is_grounded: grounded,
                        velocity: CLIMB_UP,
                        jump_buffer: FROZEN_JUMP_BUFFER,
                        drop_through_timer: DROP_THROUGH_TIME,
                        ..default()
                    },
                    Transform::default(),
                ))
                .id();

            app.update();
            let first = ladder_sample(&app, player);
            assert!(
                (first.jump_buffer - (FROZEN_JUMP_BUFFER - FIXED_DT)).abs() < 1e-6,
                "Merdivende (yerde: {}) jump_buffer donmuş: bir adım sonra beklenen {:.4}, çıkan {:.4}",
                grounded,
                FROZEN_JUMP_BUFFER - FIXED_DT,
                first.jump_buffer
            );
            assert!(
                (first.drop_timer - (DROP_THROUGH_TIME - FIXED_DT)).abs() < 1e-6,
                "Merdivende (yerde: {}) drop_through_timer donmuş: bir adım sonra beklenen {:.4}, çıkan {:.4}",
                grounded,
                DROP_THROUGH_TIME - FIXED_DT,
                first.drop_timer
            );

            let expiry = (FROZEN_JUMP_BUFFER.max(DROP_THROUGH_TIME) / FIXED_DT).ceil() as usize + 2;
            for _ in 0..expiry {
                app.update();
            }
            let last = ladder_sample(&app, player);
            assert!(
                last.jump_buffer <= 0.0 && last.drop_timer <= 0.0,
                "Merdivende (yerde: {}) {} adım sonra iki istek de sönmüş olmalı: jump_buffer {:.4}, drop_through_timer {:.4}",
                grounded,
                expiry + 1,
                last.jump_buffer,
                last.drop_timer
            );
        }
    }

    // ---- Değişken zıplama (test_variable_jump_)
    // Gerçek PlayerPlugin zinciri ve klavye. Ölçü: ayakların kalkış noktasından yüksekliği.

    // Kısa zıplamanın kabul sınırları (yalnız tap_is_a_short_jump ve one_step_press). Bırakılma
    // zıplamanın başladığı adımda da bir adım sonra da görülebilir: iki yazılış da bu aralıkta
    // kalır. Bugünkü yazılışta (bir adım sonra) JUMP_CUT_GRAVITY 2,23..3,16 arasındayken sığar; bunun
    // dışına çıkarsa bu iki testin sınırları Mustafa'nın kararıyla güncellenir.
    const SHORT_JUMP_MIN: f32 = 1.11 * TILE;
    const SHORT_JUMP_MAX: f32 = 1.5 * TILE;

    // Bir fizik adımında normal yerçekiminin dikey hızdan aldığı pay (px/sn).
    fn normal_pull() -> f32 {
        jump_gravity(JUMP_HEIGHT, JUMP_TIME_TO_APEX) * FIXED_DT
    }

    // Artmış yerçekimi `seen` numaralı adımdan itibaren işlerse zıplamanın tepesi: 64 Hz'te adım
    // adım integrasyon (ilk adım 1).
    fn cut_jump_apex(seen: usize) -> f32 {
        let mut velocity = jump_velocity(JUMP_HEIGHT, JUMP_TIME_TO_APEX);
        let mut height = 0.0;
        for step in 1.. {
            let weight = if step >= seen { JUMP_CUT_GRAVITY } else { 1.0 };
            velocity -= normal_pull() * weight;
            if velocity <= 0.0 {
                break;
            }
            height += velocity * FIXED_DT;
        }
        height
    }

    // Tuş hiç bırakılmadan bugünkü tam zıplamanın tepesi.
    fn full_jump_apex() -> f32 {
        cut_jump_apex(usize::MAX)
    }

    // Düz zeminde ayakta duran oyuncu.
    fn variable_scene() -> (App, Entity) {
        let (mut app, world) = ladder_plugin_app();
        spawn_floor(&mut app, -20, 20, 0.0);
        let player = spawn_climber(&mut app, world, standing(), 0.0, FLOOR_TOP);
        (app, player)
    }

    // Merdivenin ortasında asılı oyuncunun ayak y'si.
    const LADDER_JUMP_FEET: f32 = 2.0 * TILE;

    fn variable_ladder_scene(state: Player) -> (App, Entity) {
        let (mut app, world) = ladder_plugin_app();
        ladder_scene(&mut app);
        let player = spawn_climber(&mut app, world, state, LADDER_X, LADDER_JUMP_FEET);
        (app, player)
    }

    fn feet_of(app: &App, player: Entity) -> f32 {
        ladder_sample(app, player).feet
    }

    fn jump_state(app: &App, player: Entity) -> Option<Jump> {
        app.world().get::<Player>(player).unwrap().jump
    }

    // Bir adımın sonunda görülenler.
    #[derive(Clone, Copy, Debug)]
    struct JumpSample {
        feet: f32,
        vel_y: f32,
        grounded: bool,
        on_ladder: bool,
        ledge: bool,
        state: Option<Jump>,
    }

    fn jump_step(app: &mut App, player: Entity) -> JumpSample {
        let s = ladder_step(app, player);
        JumpSample {
            feet: s.feet,
            vel_y: s.vel.y,
            grounded: s.grounded,
            on_ladder: s.on_ladder,
            ledge: s.ledge,
            state: jump_state(app, player),
        }
    }

    // Bir uçuş: her adımdan önce `keys(app, adım)` klavyeyi oynatır (ilk adım 1). Oyuncu havalanıp
    // yeniden yere basınca biter. samples[i] = i + 1. adımın sonu.
    fn flight(app: &mut App, player: Entity, mut keys: impl FnMut(&mut App, usize)) -> Vec<JumpSample> {
        let mut samples: Vec<JumpSample> = Vec::new();
        for step in 1..=200 {
            keys(app, step);
            let airborne = samples.iter().any(|s| !s.grounded);
            samples.push(jump_step(app, player));
            if airborne && samples.last().unwrap().grounded {
                return samples;
            }
        }
        panic!("Kurulum: oyuncu 200 adımda havalanıp yere inmedi");
    }

    fn rise_of(samples: &[JumpSample], start_feet: f32) -> f32 {
        samples.iter().map(|s| s.feet).fold(start_feet, f32::max) - start_feet
    }

    // `key` `held` adım boyunca basılı tutulur. held = 0: ilk fizik adımından önce basılıp
    // bırakılır.
    fn hold(key: KeyCode, held: usize) -> impl FnMut(&mut App, usize) {
        move |app, step| {
            if step == 1 {
                press(app, key);
            }
            if step == held + 1 {
                release(app, key);
            }
        }
    }

    // Tuş hiç bırakılmaz.
    const NEVER: usize = 1000;

    fn ground_jump(key: KeyCode, held: usize) -> Vec<JumpSample> {
        let (mut app, player) = variable_scene();
        flight(&mut app, player, hold(key, held))
    }

    fn ground_apex(key: KeyCode, held: usize) -> f32 {
        rise_of(&ground_jump(key, held), FLOOR_TOP)
    }

    fn assert_short_jump(apex: f32, what: &str) {
        assert!(
            (SHORT_JUMP_MIN..=SHORT_JUMP_MAX).contains(&apex),
            "{}: kısa zıplama {:.2}..{:.2} karo olmalı, oyuncu {:.2} karo yükseldi",
            what,
            SHORT_JUMP_MIN / TILE,
            SHORT_JUMP_MAX / TILE,
            apex / TILE
        );
    }

    // `held` adım basılı kalan tuşun bırakılışı `held + 1`. adımda ya da bir sonrakinde görülür.
    // Katsayı kaç olursa olsun tepe bu iki anın arasında kalır.
    fn assert_released_jump(apex: f32, held: usize, what: &str) {
        let (lowest, highest) = (cut_jump_apex(held + 1), cut_jump_apex(held + 2));
        assert!(
            (lowest - 0.01..=highest + 0.01).contains(&apex),
            "{}: bırakılan zıplama {:.2}..{:.2} karo olmalı, oyuncu {:.2} karo yükseldi",
            what,
            lowest / TILE,
            highest / TILE,
            apex / TILE
        );
    }

    fn assert_full_jump(apex: f32, what: &str) {
        assert!(
            (apex - full_jump_apex()).abs() < 0.01,
            "{}: tam zıplama {:.2} karo olmalı, oyuncu {:.2} karo yükseldi",
            what,
            full_jump_apex() / TILE,
            apex / TILE
        );
    }

    // `from` numaralı adımdan itibaren, yükselerek girilen her havadaki adımda artmış yerçekimi.
    fn assert_heavy_while_rising(samples: &[JumpSample], from: usize, what: &str) {
        let expected = normal_pull() * JUMP_CUT_GRAVITY;
        let mut checked = 0;
        for step in from..=samples.len() {
            let (before, now) = (samples[step - 2], samples[step - 1]);
            if before.vel_y <= 0.0 || now.grounded {
                continue;
            }
            checked += 1;
            let lost = before.vel_y - now.vel_y;
            assert!(
                (lost - expected).abs() < 1e-2,
                "{}: tuş bırakıldı ama {}. adımda yerçekimi artmadı: hız {:.1} azaldı, beklenen {:.1}",
                what,
                step,
                lost,
                expected
            );
        }
        assert!(checked > 0, "Kurulum: {}: {}. adımdan sonra yükselen adım kalmadı", what, from);
    }

    // Tepeden sonra her havadaki adımda yerçekimi bugünküyle aynı.
    fn assert_normal_fall(samples: &[JumpSample], what: &str) {
        let mut checked = 0;
        for step in 2..=samples.len() {
            let (before, now) = (samples[step - 2], samples[step - 1]);
            if before.vel_y > 0.0 || before.grounded || now.grounded {
                continue;
            }
            checked += 1;
            let lost = before.vel_y - now.vel_y;
            assert!(
                (lost - normal_pull()).abs() < 1e-2,
                "{}: düşüş değişti: {}. adımda hız {:.1} azaldı, bugünkü {:.1}",
                what,
                step,
                lost,
                normal_pull()
            );
        }
        assert!(checked > 0, "Kurulum: {}: düşüş adımı yok", what);
    }

    #[test]
    fn test_variable_jump_held_key_reaches_todays_full_height() {
        for key in JUMP_KEYS {
            assert_full_jump(ground_apex(key, NEVER), &format!("{:?} basılı tutuluyor", key));
        }
    }

    #[test]
    fn test_variable_jump_tap_is_a_short_jump() {
        for key in JUMP_KEYS {
            assert_short_jump(
                ground_apex(key, 0),
                &format!("{:?} basılıp hemen bırakıldı", key),
            );
        }
    }

    #[test]
    fn test_variable_jump_one_step_press_is_a_short_jump() {
        for key in JUMP_KEYS {
            assert_short_jump(
                ground_apex(key, 1),
                &format!("{:?} tek fizik adımı basılı kaldı", key),
            );
        }
    }

    #[test]
    fn test_variable_jump_longer_press_never_jumps_lower() {
        let mut previous = ground_apex(KeyCode::Space, 0);
        for held in 1..=24 {
            let apex = ground_apex(KeyCode::Space, held);
            assert!(
                apex >= previous - 0.01,
                "{} adımlık basış {} adımlıktan alçak zıplattı: {:.2} < {:.2} px",
                held,
                held - 1,
                apex,
                previous
            );
            previous = apex;
        }
    }

    #[test]
    fn test_variable_jump_longer_press_jumps_higher() {
        let apexes: Vec<f32> = [2, 4, 8, NEVER]
            .into_iter()
            .map(|held| ground_apex(KeyCode::Space, held))
            .collect();
        assert!(
            apexes.windows(2).all(|pair| pair[1] > pair[0] + 1.0),
            "Basış uzadıkça zıplama yükselmeli (2, 4, 8 adım ve hiç bırakmadan): tepeler {:?} px",
            apexes
        );
    }

    #[test]
    fn test_variable_jump_release_raises_gravity_without_cutting_the_speed() {
        for key in JUMP_KEYS {
            let samples = ground_jump(key, 4);
            let heaviest = normal_pull() * JUMP_CUT_GRAVITY;
            for step in 2..=samples.len() {
                let (before, now) = (samples[step - 2], samples[step - 1]);
                if now.grounded {
                    continue;
                }
                let lost = before.vel_y - now.vel_y;
                assert!(
                    lost <= heaviest + 1e-2,
                    "{:?}: {}. adımda yükselme hızı birden kesildi: {:.1} azaldı, en fazla {:.1}",
                    key,
                    step,
                    lost,
                    heaviest
                );
            }
            // Tuş 5. adımdan önce bırakıldı; 6. adımdan itibaren artmış yerçekimi kesin işliyor.
            assert_heavy_while_rising(&samples, 6, &format!("{:?}", key));
        }
    }

    #[test]
    fn test_variable_jump_fall_uses_todays_gravity() {
        for held in [0, 1, 4, 8, NEVER] {
            assert_normal_fall(
                &ground_jump(KeyCode::Space, held),
                &format!("{} adımlık basış", held),
            );
        }
    }

    #[test]
    fn test_variable_jump_pressing_again_does_not_restore_height() {
        let released_apex = ground_apex(KeyCode::Space, 2);
        assert_released_jump(released_apex, 2, "Space 2 adım basılı kalıp bırakıldı");
        // Aynı tuşa ya da başka bir zıplama tuşuna yeniden basıp tutmak.
        for again in JUMP_KEYS {
            let (mut app, player) = variable_scene();
            let mut first = hold(KeyCode::Space, 2);
            let samples = flight(&mut app, player, |app, step| {
                first(app, step);
                if step == 4 {
                    press(app, again);
                }
            });
            let apex = rise_of(&samples, FLOOR_TOP);
            assert!(
                (apex - released_apex).abs() < 0.01,
                "Bırakıp {:?} tuşuna yeniden basmak tepeyi yükseltti: {:.2} karo, basmadan {:.2} karo",
                again,
                apex / TILE,
                released_apex / TILE
            );
        }
    }

    #[test]
    fn test_variable_jump_any_held_jump_key_counts_as_held() {
        for (kept, dropped) in [
            (KeyCode::Space, KeyCode::KeyW),
            (KeyCode::KeyW, KeyCode::Space),
            (KeyCode::ArrowUp, KeyCode::Space),
            (KeyCode::Space, KeyCode::ArrowUp),
        ] {
            let what = format!("{:?} tutuluyor, {:?} bırakıldı", kept, dropped);
            let (mut app, player) = variable_scene();
            let samples = flight(&mut app, player, |app, step| {
                if step == 1 {
                    press(app, kept);
                    press(app, dropped);
                }
                if step == 3 {
                    release(app, dropped);
                }
                if step == 8 {
                    release(app, kept);
                }
            });
            for step in 2..=7 {
                let lost = samples[step - 2].vel_y - samples[step - 1].vel_y;
                assert!(
                    (lost - normal_pull()).abs() < 1e-2,
                    "{}: öbür zıplama tuşu hâlâ basılıyken {}. adımda yerçekimi arttı: hız {:.1} azaldı, beklenen {:.1}",
                    what,
                    step,
                    lost,
                    normal_pull()
                );
            }
            assert_heavy_while_rising(&samples, 9, &format!("{}, sonra {:?} de bırakıldı", what, kept));
        }
    }

    #[test]
    fn test_variable_jump_ladder_jump_held_reaches_full_height() {
        let (mut app, player) = variable_ladder_scene(climbing());
        let samples = flight(&mut app, player, hold(KeyCode::Space, NEVER));
        assert_full_jump(rise_of(&samples, LADDER_JUMP_FEET), "Merdivenden atlama, Space tutuluyor");
    }

    #[test]
    fn test_variable_jump_ladder_jump_tap_is_a_short_jump() {
        for held in [0, 1] {
            let (mut app, player) = variable_ladder_scene(climbing());
            let samples = flight(&mut app, player, hold(KeyCode::Space, held));
            assert_released_jump(
                rise_of(&samples, LADDER_JUMP_FEET),
                held,
                &format!("Merdivenden atlama, Space {} adım basılı", held),
            );
            assert_normal_fall(&samples, "Merdivenden kısa atlama");
        }
    }

    #[test]
    fn test_variable_jump_release_in_a_frame_without_a_step_is_not_lost() {
        // Bırakma, fizik adımı düşmeyen bir karede oldu: kare biterken just_released silinir,
        // sonraki adım yalnız tuşun artık basılı olmadığını görür.
        let (mut app, player) = variable_scene();
        let samples = flight(&mut app, player, |app, step| {
            if step == 1 {
                press(app, KeyCode::Space);
            }
            if step == 5 {
                release(app, KeyCode::Space);
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
            }
        });
        assert_released_jump(
            rise_of(&samples, FLOOR_TOP),
            4,
            "Fizik adımı düşmeyen karede bırakılan Space",
        );
    }

    #[test]
    fn test_variable_jump_buffered_tap_released_before_landing_is_a_short_jump() {
        // Oyuncu zeminin 6 px üstünde düşerken basıp bırakır: zıplama inince, tampondan gelir.
        let (mut app, world) = ladder_plugin_app();
        spawn_floor(&mut app, -20, 20, 0.0);
        let player = spawn_climber(&mut app, world, Player::default(), 0.0, FLOOR_TOP + 6.0);
        press(&mut app, KeyCode::Space);
        release(&mut app, KeyCode::Space);
        let mut landed_at = None;
        let mut apex: f32 = 0.0;
        for _ in 0..80 {
            let s = jump_step(&mut app, player);
            if s.grounded {
                landed_at.get_or_insert(s.feet);
            }
            if let Some(feet) = landed_at {
                apex = apex.max(s.feet - feet);
            }
        }
        assert_released_jump(apex, 0, "İnişten önce basılıp bırakılan tampon zıplaması");
    }

    #[test]
    fn test_variable_jump_next_jump_forgets_the_previous_release() {
        // 1. Kısa zıplamanın ardından tutulan tuş tam zıplatır.
        let (mut app, player) = variable_scene();
        let short = flight(&mut app, player, hold(KeyCode::Space, 0));
        assert_released_jump(rise_of(&short, FLOOR_TOP), 0, "İlk zıplama");
        // İniş ayağı zemine tam oturtmayabilir: ikinci yükseklik indiği yerden ölçülür.
        let landed = feet_of(&app, player);
        let full = flight(&mut app, player, hold(KeyCode::Space, NEVER));
        assert_full_jump(rise_of(&full, landed), "Kısa zıplamadan sonraki tutulan zıplama");

        // 2. Kapanmadan kalmış bir durum olsa bile yeni zıplama baştan başlar: yerden ve
        //    merdivenden.
        let stale = Some(Jump { released: true });
        let ground = Player { jump: stale, ..standing() };
        let ladder = Player { jump: stale, ..climbing() };
        for (what, scene) in [
            ("yerden", {
                let (mut app, world) = ladder_plugin_app();
                spawn_floor(&mut app, -20, 20, 0.0);
                let player = spawn_climber(&mut app, world, ground, 0.0, FLOOR_TOP);
                (app, player, FLOOR_TOP)
            }),
            ("merdivenden", {
                let (app, player) = variable_ladder_scene(ladder);
                (app, player, LADDER_JUMP_FEET)
            }),
        ] {
            let (mut app, player, start) = scene;
            press(&mut app, KeyCode::Space);
            let first = jump_step(&mut app, player);
            assert_eq!(
                first.state,
                Some(Jump { released: false }),
                "{} zıplama eski \"bırakıldı\" işaretiyle başladı: tuş tutulduğu hâlde kısa zıplar",
                what
            );
            let mut highest = first.feet;
            for _ in 0..60 {
                highest = highest.max(jump_step(&mut app, player).feet);
            }
            assert_full_jump(highest - start, &format!("Eski işaretten sonra {} zıplama", what));
        }
    }

    #[test]
    fn test_variable_jump_state_closes_at_the_apex() {
        for held in [2, NEVER] {
            let samples = ground_jump(KeyCode::Space, held);
            assert!(
                samples[0].state.is_some(),
                "Zıplama başladı ama \"zıplıyor\" durumu açılmadı: tuşu bırakmak tepeyi değiştiremez"
            );
            for step in 2..=samples.len() {
                if samples[step - 2].vel_y <= 0.0 {
                    assert_eq!(
                        samples[step - 1].state,
                        None,
                        "{}. adımda oyuncu düşüyor ama zıplama durumu hâlâ açık",
                        step
                    );
                }
            }
        }
    }

    #[test]
    fn test_variable_jump_ceiling_bonk_falls_with_normal_gravity() {
        // Tavanın alt kenarı başın 12 px üstünde.
        let ceiling_bottom = FLOOR_TOP + 2.0 * H.y + 12.0;
        for held in [0, NEVER] {
            let (mut app, player) = variable_scene();
            spawn_floor(&mut app, -2, 2, ceiling_bottom + TILE / 2.0);
            let samples = flight(&mut app, player, hold(KeyCode::Space, held));
            let apex = rise_of(&samples, FLOOR_TOP);
            assert!(apex <= 12.6, "Kurulum: oyuncu tavana çarpmalı, {:.2} px yükseldi", apex);
            assert_normal_fall(&samples, &format!("Tavana çarpan zıplama ({} adım basılı)", held));
            assert_eq!(
                samples.last().unwrap().state,
                None,
                "Tavana çarpıp inen oyuncuda zıplama durumu açık kaldı"
            );
        }
    }

    #[test]
    fn test_variable_jump_landing_closes_the_state() {
        // Durum elle verilmez. Önce serbest zıplamada açıldığı görülür.
        let (mut app, player) = variable_scene();
        press(&mut app, KeyCode::Space);
        assert!(
            jump_step(&mut app, player).state.is_some(),
            "Zıplama başladı ama \"zıplıyor\" durumu açılmadı"
        );
        // Sonra tavanın başa tam değdiği yerde zıplanır: oyuncu aynı adımda yine yerdedir ve
        // tepeden düşüş hiç yaşanmaz.
        for held in [0, NEVER] {
            let (mut app, player) = variable_scene();
            spawn_floor(&mut app, -2, 2, FLOOR_TOP + 2.0 * H.y + TILE / 2.0);
            let mut keys = hold(KeyCode::Space, held);
            keys(&mut app, 1);
            let first = jump_step(&mut app, player);
            assert!(
                first.grounded && first.feet <= FLOOR_TOP + 0.5,
                "Kurulum: tavan başa değiyor, oyuncu aynı adımda yerde olmalı"
            );
            keys(&mut app, 2);
            let second = jump_step(&mut app, player);
            assert!(second.grounded, "Kurulum: oyuncu yerde kalmalı");
            assert_eq!(
                second.state, None,
                "Yere inen oyuncuda zıplama durumu açık kaldı ({} adım basılı)",
                held
            );
        }
    }

    #[test]
    fn test_variable_jump_nothing_but_a_takeoff_opens_the_state() {
        // Zıplamadan yukarı giden oyuncu (ileride savrulma), hiçbir tuş basılı değil.
        let (mut app, world) = ladder_plugin_app();
        spawn_floor(&mut app, -20, 20, 0.0);
        let thrown = Player {
            velocity: Vec2::new(0.0, 300.0),
            ..default()
        };
        let player = spawn_climber(&mut app, world, thrown, 0.0, FLOOR_TOP + 4.0 * TILE);
        let mut before = 300.0;
        for step in 1..=6 {
            let s = jump_step(&mut app, player);
            let lost = before - s.vel_y;
            assert!(
                (lost - normal_pull()).abs() < 1e-2,
                "Zıplamayan oyuncuya {}. adımda başka yerçekimi işledi: hız {:.1} azaldı, beklenen {:.1}",
                step,
                lost,
                normal_pull()
            );
            assert_eq!(
                s.state, None,
                "{}. adımda zıplamayan oyuncuda zıplama durumu açıldı",
                step
            );
            before = s.vel_y;
        }
    }

    #[test]
    fn test_variable_jump_grabbing_a_ladder_closes_the_state() {
        // Merdivenin dibinden zıplayıp havada W ile tutunmak.
        let (mut app, world) = ladder_plugin_app();
        ladder_scene(&mut app);
        let player = spawn_climber(&mut app, world, standing(), LADDER_X, FLOOR_TOP);
        press(&mut app, KeyCode::Space);
        let mut before = jump_step(&mut app, player);
        for _ in 0..3 {
            before = jump_step(&mut app, player);
        }
        assert!(
            !before.on_ladder && before.vel_y > 0.0,
            "Kurulum: oyuncu yükseliyor olmalı"
        );
        assert!(
            before.state.is_some(),
            "Zıplayan oyuncuda \"zıplıyor\" durumu açık değil"
        );
        release(&mut app, KeyCode::Space);
        press(&mut app, KeyCode::KeyW);
        let grab = jump_step(&mut app, player);
        assert!(grab.on_ladder, "Kurulum: W merdivene tutundurmalı");
        let s = jump_step(&mut app, player);
        assert!(s.on_ladder, "Kurulum: oyuncu merdivende kalmalı");
        assert_eq!(s.state, None, "Merdivene tutunan oyuncuda zıplama durumu açık kaldı");
    }

    #[test]
    fn test_variable_jump_climbing_a_ledge_closes_the_state() {
        for spot in FROZEN_SPOTS {
            let (mut app, player) = frozen_scene(spot);
            press(&mut app, KeyCode::KeyD);
            press(&mut app, KeyCode::Space);
            let mut samples = vec![jump_step(&mut app, player)];
            while !samples.last().unwrap().ledge {
                assert!(samples.len() < 150, "Kurulum: {:?}: oyuncu kenara tutunamadı", spot);
                samples.push(jump_step(&mut app, player));
            }
            assert!(
                samples[0].state.is_some(),
                "{:?}: zıplayan oyuncuda \"zıplıyor\" durumu açık değil",
                spot
            );
            // Tutunma adımından sonraki ilk adımdan tırmanışın sonrasına kadar.
            for step in 1..=frozen_climb_steps() + 3 {
                assert_eq!(
                    jump_step(&mut app, player).state,
                    None,
                    "{:?}: kenara tırmanan oyuncuda zıplama durumu açık kaldı (tutunmadan {} adım sonra)",
                    spot,
                    step
                );
            }
        }
    }

}
