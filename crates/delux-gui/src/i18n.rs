//! Interface languages: English, Portuguese, Simplified and Traditional Chinese.
//!
//! Every message needs all four translations or the code does not compile. The
//! Chinese texts deserve a review by a native speaker.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Pt,
    ZhHans,
    ZhHant,
}

impl Lang {
    pub const ALL: [Lang; 4] = [Lang::En, Lang::Pt, Lang::ZhHans, Lang::ZhHant];

    /// Name in its own language, for the selector.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Pt => "Português",
            Lang::ZhHans => "简体中文",
            Lang::ZhHant => "繁體中文",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Pt => "pt",
            Lang::ZhHans => "zh-Hans",
            Lang::ZhHant => "zh-Hant",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code() == code.trim())
    }

    /// Picks the language from the system locale (`pt-BR`, `zh-TW`...).
    pub fn from_locale(locale: &str) -> Lang {
        let l = locale.to_ascii_lowercase().replace('_', "-");
        if l.starts_with("pt") {
            Lang::Pt
        } else if l.starts_with("zh") {
            let traditional =
                l.contains("hant") || ["-tw", "-hk", "-mo"].iter().any(|r| l.contains(r));
            if traditional {
                Lang::ZhHant
            } else {
                Lang::ZhHans
            }
        } else {
            Lang::En
        }
    }
}

macro_rules! messages {
    ($($key:ident { en: $en:expr, pt: $pt:expr, zh_hans: $zs:expr, zh_hant: $zt:expr $(,)? })*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Msg { $($key),* }

        impl Msg {
            #[cfg(test)]
            pub const ALL: &'static [Msg] = &[$(Msg::$key),*];

            pub fn tr(self, lang: Lang) -> &'static str {
                match self {
                    $(Msg::$key => match lang {
                        Lang::En => $en,
                        Lang::Pt => $pt,
                        Lang::ZhHans => $zs,
                        Lang::ZhHant => $zt,
                    }),*
                }
            }
        }
    };
}

/// Replaces each `{}` with the arguments, in order.
pub fn fill(template: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut args = args.iter();
    let mut rest = template;
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        out.push_str(args.next().copied().unwrap_or(""));
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

messages! {
    Connected {
        en: "connected", pt: "conectado", zh_hans: "已连接", zh_hant: "已連線",
    }
    NoConnection {
        en: "no connection", pt: "sem conexão", zh_hans: "未连接", zh_hant: "未連線",
    }
    Searching {
        en: "looking for the receiver…", pt: "procurando o receptor…",
        zh_hans: "正在查找接收器…", zh_hant: "正在尋找接收器…",
    }
    MouseAsleep {
        en: "mouse asleep or off (move it)", pt: "mouse dormindo ou desligado (mexa nele)",
        zh_hans: "鼠标已休眠或关闭（请移动鼠标）", zh_hant: "滑鼠已休眠或關閉（請移動滑鼠）",
    }
    UnknownModel {
        en: "unknown model", pt: "modelo desconhecido", zh_hans: "未知型号", zh_hant: "未知型號",
    }
    BatteryWaiting {
        en: "battery: waiting for the mouse", pt: "bateria: aguardando o mouse",
        zh_hans: "电量：等待鼠标", zh_hant: "電量：等待滑鼠",
    }
    Discharging {
        en: "discharging", pt: "descarregando", zh_hans: "放电中", zh_hant: "放電中",
    }
    Charging {
        en: "charging", pt: "carregando", zh_hans: "充电中", zh_hant: "充電中",
    }
    Full {
        en: "fully charged", pt: "carga completa", zh_hans: "已充满", zh_hant: "已充滿",
    }
    HelpBattery {
        en: "While charging, the mouse freezes the percentage at the last value it measured.",
        pt: "Enquanto carrega, o mouse congela o percentual no último valor medido.",
        zh_hans: "充电时，鼠标会将电量百分比固定为最后一次测量的值。",
        zh_hant: "充電時，滑鼠會將電量百分比固定為最後一次測量的值。",
    }
    Language {
        en: "Language", pt: "Idioma", zh_hans: "语言", zh_hant: "語言",
    }
    DpiTitle {
        en: "DPI", pt: "DPI", zh_hans: "DPI", zh_hant: "DPI",
    }
    ColOn {
        en: "On", pt: "Ligado", zh_hans: "启用", zh_hant: "啟用",
    }
    ColStage {
        en: "Stage", pt: "Estágio", zh_hans: "档位", zh_hant: "檔位",
    }
    ColColor {
        en: "Color", pt: "Cor", zh_hans: "颜色", zh_hant: "顏色",
    }
    AddStage {
        en: "+ Add stage", pt: "+ Adicionar estágio", zh_hans: "+ 添加档位", zh_hant: "+ 新增檔位",
    }
    RemoveStage {
        en: "Remove the last stage", pt: "Remover o último estágio",
        zh_hans: "删除最后一个档位", zh_hant: "移除最後一個檔位",
    }
    ApplyDpi {
        en: "Apply DPI", pt: "Aplicar DPI", zh_hans: "应用 DPI", zh_hant: "套用 DPI",
    }
    PollingTitle {
        en: "Polling rate", pt: "Polling rate", zh_hans: "回报率", zh_hant: "回報率",
    }
    ApplyPolling {
        en: "Apply polling rate", pt: "Aplicar polling", zh_hans: "应用回报率", zh_hant: "套用回報率",
    }
    NeedMouse {
        en: "connect a mouse with a confirmed layout to apply",
        pt: "conecte um mouse com layout confirmado para aplicar",
        zh_hans: "请连接已确认布局的鼠标后再应用",
        zh_hant: "請連接已確認配置的滑鼠後再套用",
    }
    HelpDpi {
        en: "DPI is the sensor sensitivity: how many counts the cursor moves per inch you move the mouse. Higher is faster.\nThe mouse's DPI button cycles through the enabled stages, and its indicator shows the stage color when you switch.",
        pt: "DPI é a sensibilidade do sensor: quantos pontos o cursor anda para cada polegada que você move o mouse. Quanto maior, mais rápido o cursor.\nO botão de DPI do mouse alterna entre os estágios que estiverem ligados, e o indicador do mouse mostra a cor do estágio ao trocar.",
        zh_hans: "DPI 是传感器灵敏度：鼠标每移动一英寸，光标移动的点数。数值越高，光标越快。\n鼠标上的 DPI 按钮会在已启用的档位间切换，切换时指示灯会显示该档位的颜色。",
        zh_hant: "DPI 是感測器靈敏度：滑鼠每移動一英吋，游標移動的點數。數值越高，游標越快。\n滑鼠上的 DPI 按鈕會在已啟用的檔位間切換，切換時指示燈會顯示該檔位的顏色。",
    }
    HelpStageOn {
        en: "Disabled stages are skipped by the mouse's DPI button. At least one must stay on.",
        pt: "Estágios desligados são pulados pelo botão de DPI do mouse. Pelo menos um precisa ficar ligado.",
        zh_hans: "已禁用的档位会被鼠标的 DPI 按钮跳过。至少要保留一个启用。",
        zh_hant: "已停用的檔位會被滑鼠的 DPI 按鈕跳過。至少要保留一個啟用。",
    }
    HelpStageNow {
        en: "Stage in use right now. Selecting one applies it to the mouse immediately.",
        pt: "Estágio em uso agora. Ao selecionar um, ele é aplicado ao mouse na hora.",
        zh_hans: "当前使用的档位。选择后会立即应用到鼠标。",
        zh_hant: "目前使用的檔位。選擇後會立即套用到滑鼠。",
    }
    HelpColor {
        en: "Color the mouse indicator shows when entering this stage.",
        pt: "Cor que o indicador do mouse mostra ao entrar neste estágio.",
        zh_hans: "进入此档位时，鼠标指示灯显示的颜色。",
        zh_hant: "進入此檔位時，滑鼠指示燈顯示的顏色。",
    }
    HelpPolling {
        en: "How many times per second the mouse reports its position to the PC. Higher values make movement smoother and cut latency, but use more CPU and battery. 2000 Hz and above only pay off on PCs and games that can keep up.",
        pt: "Quantas vezes por segundo o mouse informa sua posição ao PC. Valores altos deixam o movimento mais suave e reduzem a latência, mas usam mais processador e gastam mais bateria. 2000 Hz ou mais só compensa em PCs e jogos que aguentam essa taxa.",
        zh_hans: "鼠标每秒向电脑回报位置的次数。数值越高，移动越平滑、延迟越低，但会占用更多 CPU 并更耗电。2000 Hz 及以上只有在电脑和游戏能跟上时才有意义。",
        zh_hant: "滑鼠每秒向電腦回報位置的次數。數值越高，移動越平滑、延遲越低，但會佔用更多 CPU 並更耗電。2000 Hz 以上只有在電腦和遊戲跟得上時才有意義。",
    }
    StatusReady {
        en: "ready", pt: "pronto", zh_hans: "就绪", zh_hant: "就緒",
    }
    StatusSent {
        en: "{}: sent. The 8K receiver gives no confirmation, check on the mouse. If nothing changed, move the mouse and apply again.",
        pt: "{}: enviado. O receptor 8K não confirma, confira no mouse. Se nada mudou, mexa o mouse e aplique de novo.",
        zh_hans: "{}：已发送。8K 接收器不会返回确认，请在鼠标上确认效果。如果没有变化，请移动鼠标后重新应用。",
        zh_hant: "{}：已傳送。8K 接收器不會回傳確認，請在滑鼠上確認效果。如果沒有變化，請移動滑鼠後重新套用。",
    }
    StatusError {
        en: "error: {}", pt: "erro: {}", zh_hans: "错误：{}", zh_hant: "錯誤：{}",
    }
    StatusBadProfile {
        en: "saved profile unreadable, using defaults: {}",
        pt: "perfil salvo ilegível, usando o padrão: {}",
        zh_hans: "已保存的配置无法读取，改用默认值：{}",
        zh_hant: "已儲存的設定檔無法讀取，改用預設值：{}",
    }
    StatusWorkerStopped {
        en: "the mouse thread stopped", pt: "a thread do mouse parou",
        zh_hans: "鼠标通信线程已停止", zh_hant: "滑鼠通訊執行緒已停止",
    }
    NameDpi {
        en: "DPI", pt: "DPI", zh_hans: "DPI", zh_hant: "DPI",
    }
    NamePolling {
        en: "polling rate", pt: "polling", zh_hans: "回报率", zh_hant: "回報率",
    }
    NameSensorOptions {
        en: "sensor options", pt: "opções do sensor", zh_hans: "传感器选项", zh_hant: "感測器選項",
    }
    SensorTitle {
        en: "Sensor options", pt: "Opções do sensor", zh_hans: "传感器选项", zh_hant: "感測器選項",
    }
    LodLabel {
        en: "Lift-off distance", pt: "Distância de levantamento (lift-off)",
        zh_hans: "抬起距离", zh_hant: "抬起距離",
    }
    RippleLabel {
        en: "Ripple control", pt: "Ripple control", zh_hans: "波纹控制", zh_hant: "漣漪控制",
    }
    AngleLabel {
        en: "Angle snapping", pt: "Angle snapping (correção de ângulo)",
        zh_hans: "角度修正", zh_hant: "角度修正",
    }
    MotionLabel {
        en: "Motion sync", pt: "Motion sync", zh_hans: "运动同步", zh_hant: "動態同步",
    }
    ApplySensor {
        en: "Apply sensor options", pt: "Aplicar opções do sensor",
        zh_hans: "应用传感器选项", zh_hant: "套用感測器選項",
    }
    HelpSensor {
        en: "These options travel in the same packet as the DPI stages. Applying them resends your applied DPI stages, colors and current stage unchanged; DPI edits you have not applied yet are not sent.",
        pt: "Estas opções viajam no mesmo pacote dos estágios de DPI. Aplicá-las reenvia, sem mudar, os estágios, as cores e o estágio atual que você já aplicou; edições de DPI ainda não aplicadas não são enviadas.",
        zh_hans: "这些选项与 DPI 档位在同一个数据包中发送。应用时会原样重新发送你已应用的档位、颜色和当前档位；尚未应用的 DPI 修改不会被发送。",
        zh_hant: "這些選項與 DPI 檔位在同一個封包中傳送。套用時會原樣重新傳送你已套用的檔位、顏色和目前檔位；尚未套用的 DPI 修改不會被傳送。",
    }
    HelpLod {
        en: "How high you can lift the mouse before the sensor stops tracking. 1 mm stops almost at once, which avoids cursor drift when you reposition the mouse; 2 mm keeps tracking a little longer.",
        pt: "A que altura você pode levantar o mouse antes de o sensor parar de rastrear. Com 1 mm ele para quase na hora, o que evita o cursor se mexer quando você reposiciona o mouse; com 2 mm ele continua rastreando um pouco mais.",
        zh_hans: "鼠标抬起多高后传感器会停止追踪。1 mm 几乎立即停止，重新摆放鼠标时光标不会漂移；2 mm 会多追踪一小段高度。",
        zh_hant: "滑鼠抬起多高後感測器會停止追蹤。1 mm 幾乎立即停止，重新擺放滑鼠時游標不會漂移；2 mm 會多追蹤一小段高度。",
    }
    HelpRipple {
        en: "Smooths the tiny jitter the sensor shows at high DPI on some surfaces. It can add a slight smoothing feel, so leave it off if you want the rawest movement.",
        pt: "Suaviza a pequena tremulação que o sensor mostra em DPI alto em algumas superfícies. Pode dar uma leve sensação de suavização; deixe desligado se quiser o movimento mais cru.",
        zh_hans: "在某些表面上、高 DPI 时平滑传感器产生的轻微抖动。可能带来轻微的平滑感，想要最原始的移动就保持关闭。",
        zh_hant: "在某些表面上、高 DPI 時平滑感測器產生的輕微抖動。可能帶來輕微的平滑感，想要最原始的移動就保持關閉。",
    }
    HelpAngle {
        en: "Straightens nearly straight lines you draw with the mouse. Useful for drawing, but it makes small diagonal moves less accurate, so most players leave it off.",
        pt: "Endireita linhas quase retas que você faz com o mouse. Ajuda em desenho, mas deixa pequenos movimentos na diagonal menos precisos; a maioria dos jogadores deixa desligado.",
        zh_hans: "把你用鼠标画出的近似直线拉直。对绘图有帮助，但会让小幅斜向移动不够精确，多数玩家会关闭它。",
        zh_hant: "把你用滑鼠畫出的近似直線拉直。對繪圖有幫助，但會讓小幅斜向移動不夠精確，多數玩家會關閉它。",
    }
    HelpMotion {
        en: "Aligns the sensor readings with the moment the PC polls the mouse, which makes movement more consistent. It can add a tiny delay, usually under 1 ms at high polling rates.",
        pt: "Alinha as leituras do sensor com o momento em que o PC consulta o mouse, deixando o movimento mais consistente. Pode somar um atraso minúsculo, geralmente abaixo de 1 ms em taxas de polling altas.",
        zh_hans: "让传感器读数与电脑查询鼠标的时刻对齐，使移动更一致。可能增加极小的延迟，在高回报率下通常不到 1 ms。",
        zh_hant: "讓感測器讀數與電腦查詢滑鼠的時刻對齊，使移動更一致。可能增加極小的延遲，在高回報率下通常不到 1 ms。",
    }
    ProfilesTitle {
        en: "Profiles", pt: "Perfis", zh_hans: "配置文件", zh_hant: "設定檔",
    }
    HelpProfiles {
        en: "A profile is a full set of settings: DPI stages, sensor options, polling rate and power. Load puts the profile on screen and sends all of it to the mouse. Apply all sends whatever is on screen, including edits you have not saved. Profiles are plain files you can copy and edit.",
        pt: "Um perfil é um conjunto completo de ajustes: estágios de DPI, opções do sensor, polling e energia. Carregar põe o perfil na tela e envia tudo ao mouse. Aplicar tudo envia o que estiver na tela, inclusive edições que você não salvou. Perfis são arquivos simples que você pode copiar e editar.",
        zh_hans: "配置文件是一整套设置：DPI 档位、传感器选项、回报率和电源。“载入”会把配置显示在界面上，并把全部内容发送到鼠标。“全部应用”会发送界面上的所有内容，包括尚未保存的修改。配置文件是普通文件，可以复制和编辑。",
        zh_hant: "設定檔是一整套設定：DPI 檔位、感測器選項、回報率和電源。「載入」會把設定顯示在介面上，並將全部內容傳送到滑鼠。「全部套用」會傳送介面上的所有內容，包括尚未儲存的修改。設定檔是一般檔案，可以複製與編輯。",
    }
    StatusNoConfigDir {
        en: "no folder to keep profiles in", pt: "sem pasta para guardar perfis",
        zh_hans: "没有可保存配置文件的文件夹", zh_hant: "沒有可儲存設定檔的資料夾",
    }
    TrayShow {
        en: "Show window", pt: "Mostrar janela", zh_hans: "显示窗口", zh_hant: "顯示視窗",
    }
    TrayProfiles {
        en: "Apply profile", pt: "Aplicar perfil", zh_hans: "应用配置", zh_hant: "套用設定檔",
    }
    TrayQuit {
        en: "Quit", pt: "Sair", zh_hans: "退出", zh_hant: "結束",
    }
    NoProfile {
        en: "(none saved)", pt: "(nenhum salvo)", zh_hans: "（没有已保存的）", zh_hant: "（沒有已儲存的）",
    }
    LoadProfile {
        en: "Load", pt: "Carregar", zh_hans: "载入", zh_hant: "載入",
    }
    ApplyProfile {
        en: "Apply all", pt: "Aplicar tudo", zh_hans: "全部应用", zh_hant: "全部套用",
    }
    SaveProfile {
        en: "Save to \"{}\"", pt: "Salvar em \"{}\"",
        zh_hans: "保存到“{}”", zh_hant: "儲存到「{}」",
    }
    DeleteProfile {
        en: "Delete", pt: "Apagar", zh_hans: "删除", zh_hant: "刪除",
    }
    SaveProfileAs {
        en: "Save current as", pt: "Salvar atual como", zh_hans: "另存为", zh_hant: "另存為",
    }
    StatusProfileLoaded {
        en: "profile \"{}\" loaded on screen, not sent to the mouse yet",
        pt: "perfil \"{}\" carregado na tela, ainda não enviado ao mouse",
        zh_hans: "配置“{}”已载入界面，尚未发送到鼠标",
        zh_hant: "設定檔「{}」已載入介面，尚未傳送到滑鼠",
    }
    StatusProfileSaved {
        en: "profile \"{}\" saved", pt: "perfil \"{}\" salvo",
        zh_hans: "配置“{}”已保存", zh_hant: "設定檔「{}」已儲存",
    }
    StatusProfileDeleted {
        en: "profile \"{}\" deleted", pt: "perfil \"{}\" apagado",
        zh_hans: "配置“{}”已删除", zh_hant: "設定檔「{}」已刪除",
    }
    StatusBadProfileName {
        en: "invalid profile name: use letters, numbers, spaces and - _ ( ) . (up to 64)",
        pt: "nome de perfil inválido: use letras, números, espaços e - _ ( ) . (até 64)",
        zh_hans: "配置名称无效：请使用字母、数字、空格和 - _ ( ) .（最多 64 个字符）",
        zh_hant: "設定檔名稱無效：請使用字母、數字、空格和 - _ ( ) .（最多 64 個字元）",
    }
    NameButtons {
        en: "buttons", pt: "botões", zh_hans: "按键", zh_hant: "按鍵",
    }
    ButtonsTitle {
        en: "Buttons", pt: "Botões", zh_hans: "按键", zh_hant: "按鍵",
    }
    HelpButtons {
        en: "Choose what each button does. The mouse keeps no copy you can read back, so the rest of the button map is sent at the official driver's factory values. The DPI button and the scroll wheel are not listed because the official driver does not offer them for this model. The mouse always needs at least one left click.",
        pt: "Escolha o que cada botão faz. O mouse não permite ler a configuração de volta, então o resto do mapa de botões é enviado com os valores de fábrica do driver oficial. O botão de DPI e a rolagem da roda não aparecem porque o driver oficial não os oferece para este modelo. O mouse sempre precisa de pelo menos um clique esquerdo.",
        zh_hans: "选择每个按键的功能。鼠标无法回读配置，因此按键映射的其余部分会按官方驱动的出厂值发送。DPI 键和滚轮滚动没有列出，因为官方驱动在此型号上不提供它们。鼠标始终至少需要一个左键。",
        zh_hant: "選擇每個按鍵的功能。滑鼠無法回讀設定，因此按鍵對應的其餘部分會依官方驅動程式的出廠值傳送。DPI 鍵和滾輪捲動沒有列出，因為官方驅動程式在此型號上不提供它們。滑鼠始終至少需要一個左鍵。",
    }
    SlotLeft {
        en: "Left button", pt: "Botão esquerdo", zh_hans: "左键", zh_hant: "左鍵",
    }
    SlotRight {
        en: "Right button", pt: "Botão direito", zh_hans: "右键", zh_hant: "右鍵",
    }
    SlotWheel {
        en: "Wheel click", pt: "Clique da roda", zh_hans: "滚轮按下", zh_hant: "滾輪按下",
    }
    SlotForward {
        en: "Side button (forward)", pt: "Botão lateral (avançar)",
        zh_hans: "侧键（前进）", zh_hant: "側鍵（前進）",
    }
    SlotBackward {
        en: "Side button (backward)", pt: "Botão lateral (voltar)",
        zh_hans: "侧键（后退）", zh_hant: "側鍵（後退）",
    }
    ApplyButtons {
        en: "Apply buttons", pt: "Aplicar botões", zh_hans: "应用按键", zh_hant: "套用按鍵",
    }
    NeedLeftClick {
        en: "keep at least one button set to left click",
        pt: "deixe pelo menos um botão como clique esquerdo",
        zh_hans: "至少要保留一个按键为左键", zh_hant: "至少要保留一個按鍵為左鍵",
    }
    ButtonsOnlyPro8k {
        en: "Buttons are only available for the M900 Pro 8K layout",
        pt: "Os botões só estão disponíveis para o layout do M900 Pro 8K",
        zh_hans: "按键设置仅适用于 M900 Pro 8K 布局", zh_hant: "按鍵設定僅適用於 M900 Pro 8K 配置",
    }
    FnLeft {
        en: "Left click", pt: "Clique esquerdo", zh_hans: "左键", zh_hant: "左鍵",
    }
    FnRight {
        en: "Right click", pt: "Clique direito", zh_hans: "右键", zh_hant: "右鍵",
    }
    FnMiddle {
        en: "Wheel click", pt: "Clique da roda", zh_hans: "滚轮按下", zh_hant: "滾輪按下",
    }
    FnBackward {
        en: "Backward", pt: "Voltar", zh_hans: "后退", zh_hant: "後退",
    }
    FnForward {
        en: "Forward", pt: "Avançar", zh_hans: "前进", zh_hant: "前進",
    }
    FnDoubleClick {
        en: "Double click", pt: "Clique duplo", zh_hans: "双击", zh_hant: "雙擊",
    }
    FnFire {
        en: "Fire button", pt: "Botão de disparo (fire)", zh_hans: "连发键（开火）", zh_hant: "連發鍵（開火）",
    }
    FnScrollUp {
        en: "Scroll up", pt: "Rolar para cima", zh_hans: "向上滚动", zh_hant: "向上捲動",
    }
    FnScrollDown {
        en: "Scroll down", pt: "Rolar para baixo", zh_hans: "向下滚动", zh_hant: "向下捲動",
    }
    FnTiltLeft {
        en: "Wheel tilt left", pt: "Inclinar a roda à esquerda", zh_hans: "滚轮左倾", zh_hant: "滾輪左傾",
    }
    FnTiltRight {
        en: "Wheel tilt right", pt: "Inclinar a roda à direita", zh_hans: "滚轮右倾", zh_hant: "滾輪右傾",
    }
    FnDpiCycle {
        en: "Cycle DPI", pt: "Alternar DPI", zh_hans: "循环切换 DPI", zh_hant: "循環切換 DPI",
    }
    FnDpiUp {
        en: "DPI up", pt: "Aumentar DPI", zh_hans: "提高 DPI", zh_hant: "提高 DPI",
    }
    FnDpiDown {
        en: "DPI down", pt: "Diminuir DPI", zh_hans: "降低 DPI", zh_hant: "降低 DPI",
    }
    FnMediaPlayer {
        en: "Open media player", pt: "Abrir o player de mídia",
        zh_hans: "打开媒体播放器", zh_hant: "開啟媒體播放器",
    }
    FnPrevTrack {
        en: "Previous track", pt: "Faixa anterior", zh_hans: "上一曲", zh_hant: "上一曲",
    }
    FnNextTrack {
        en: "Next track", pt: "Próxima faixa", zh_hans: "下一曲", zh_hant: "下一曲",
    }
    FnPlayPause {
        en: "Play / pause", pt: "Reproduzir / pausar", zh_hans: "播放 / 暂停", zh_hant: "播放 / 暫停",
    }
    FnStop {
        en: "Stop media", pt: "Parar a mídia", zh_hans: "停止播放", zh_hant: "停止播放",
    }
    FnMute {
        en: "Mute", pt: "Silenciar", zh_hans: "静音", zh_hant: "靜音",
    }
    FnVolumeUp {
        en: "Volume up", pt: "Aumentar o volume", zh_hans: "增大音量", zh_hant: "增大音量",
    }
    FnVolumeDown {
        en: "Volume down", pt: "Diminuir o volume", zh_hans: "减小音量", zh_hant: "減小音量",
    }
    FnDisabled {
        en: "Disabled", pt: "Desativado", zh_hans: "禁用", zh_hant: "停用",
    }
    NamePreamble {
        en: "preamble", pt: "preâmbulo", zh_hans: "前导包", zh_hant: "前導封包",
    }
    NamePower {
        en: "power", pt: "energia", zh_hans: "电源", zh_hant: "電源",
    }
    PowerTitle {
        en: "Power", pt: "Energia", zh_hans: "电源", zh_hant: "電源",
    }
    SleepLabel {
        en: "Sleep after", pt: "Dormir após", zh_hans: "休眠时间", zh_hant: "休眠時間",
    }
    KeyResponseLabel {
        en: "Key response time", pt: "Tempo de resposta das teclas",
        zh_hans: "按键响应时间", zh_hant: "按鍵回應時間",
    }
    ApplyPower {
        en: "Apply power settings", pt: "Aplicar energia",
        zh_hans: "应用电源设置", zh_hant: "套用電源設定",
    }
    HelpSleep {
        en: "How long the mouse can sit idle before it goes to sleep to save battery. Any movement or click wakes it up, but the first moments after waking can feel slower.",
        pt: "Quanto tempo o mouse pode ficar parado antes de dormir para economizar bateria. Qualquer movimento ou clique o acorda, mas os primeiros instantes depois de acordar podem parecer mais lentos.",
        zh_hans: "鼠标空闲多久后进入休眠以节省电量。任何移动或点击都会唤醒它，但刚唤醒的一瞬间可能会感觉稍慢。",
        zh_hant: "滑鼠閒置多久後進入休眠以節省電量。任何移動或點擊都會喚醒它，但剛喚醒的一瞬間可能會感覺稍慢。",
    }
    HelpKeyResponse {
        en: "After a click, how long the mouse ignores further presses of the same button. Lower values react faster; higher values filter out accidental double clicks caused by a worn switch.",
        pt: "Depois de um clique, por quanto tempo o mouse ignora novos toques no mesmo botão. Valores baixos respondem mais rápido; valores altos filtram cliques duplos acidentais causados por um micro switch gasto.",
        zh_hans: "点击之后，鼠标在多长时间内忽略同一按键的再次按下。数值越低响应越快；数值越高越能过滤因微动开关磨损造成的误触双击。",
        zh_hant: "點擊之後，滑鼠在多長時間內忽略同一按鍵的再次按下。數值越低回應越快；數值越高越能過濾因微動開關磨損造成的誤觸雙擊。",
    }
    StartupTitle {
        en: "Startup", pt: "Inicialização", zh_hans: "开机启动", zh_hant: "開機啟動",
    }
    StartOff {
        en: "Do not start with the OS", pt: "Não iniciar com o sistema",
        zh_hans: "不随系统启动", zh_hant: "不隨系統啟動",
    }
    StartMinimized {
        en: "Start with the OS, minimized", pt: "Iniciar com o sistema, minimizado",
        zh_hans: "随系统启动并最小化", zh_hant: "隨系統啟動並最小化",
    }
    StartNormal {
        en: "Start with the OS, in a window", pt: "Iniciar com o sistema, em janela",
        zh_hans: "随系统启动并显示窗口", zh_hant: "隨系統啟動並顯示視窗",
    }
    HelpStartup {
        en: "Registers this program in your own user's startup list, so no administrator rights are needed. Minimized keeps the window in the taskbar until you open it.",
        pt: "Registra este programa na lista de inicialização do seu próprio usuário, então não precisa de administrador. Minimizado mantém a janela na barra de tarefas até você abri-la.",
        zh_hans: "将本程序加入当前用户自己的启动列表，无需管理员权限。最小化会让窗口停留在任务栏中，直到你打开它。",
        zh_hant: "將本程式加入目前使用者自己的啟動清單，不需要管理員權限。最小化會讓視窗停留在工作列中，直到你開啟它。",
    }
    StatusStartSaved {
        en: "startup setting saved", pt: "inicialização salva",
        zh_hans: "启动设置已保存", zh_hant: "啟動設定已儲存",
    }
    Diagnostics {
        en: "Diagnostics", pt: "Diagnóstico", zh_hans: "诊断", zh_hant: "診斷",
    }
    CopyLog {
        en: "Copy log", pt: "Copiar registro", zh_hans: "复制日志", zh_hant: "複製記錄",
    }
    LogHelp {
        en: "What the program sent to the mouse and what the receiver reported. Useful when something does not apply.",
        pt: "O que o programa enviou ao mouse e o que o receptor informou. Útil quando algo não é aplicado.",
        zh_hans: "程序发送给鼠标的内容以及接收器回报的信息。设置没有生效时很有用。",
        zh_hant: "程式傳送給滑鼠的內容以及接收器回報的資訊。設定沒有生效時很有用。",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_is_filled_in_every_language() {
        for &m in Msg::ALL {
            for lang in Lang::ALL {
                assert!(!m.tr(lang).trim().is_empty(), "{m:?} is empty in {lang:?}");
            }
        }
    }

    #[test]
    fn placeholders_match_across_languages() {
        for &m in Msg::ALL {
            let n = m.tr(Lang::En).matches("{}").count();
            for lang in Lang::ALL {
                assert_eq!(m.tr(lang).matches("{}").count(), n, "{m:?} em {lang:?}");
            }
        }
    }

    #[test]
    fn fill_replaces_in_order() {
        assert_eq!(fill("a {} b {} c", &["1", "2"]), "a 1 b 2 c");
        assert_eq!(fill("no marker", &["x"]), "no marker");
        assert_eq!(fill("{}", &[]), "");
    }

    #[test]
    fn locale_mapping() {
        assert_eq!(Lang::from_locale("pt-BR"), Lang::Pt);
        assert_eq!(Lang::from_locale("pt_PT"), Lang::Pt);
        assert_eq!(Lang::from_locale("en-US"), Lang::En);
        assert_eq!(Lang::from_locale("fr-FR"), Lang::En);
        assert_eq!(Lang::from_locale("zh-CN"), Lang::ZhHans);
        assert_eq!(Lang::from_locale("zh-Hans-CN"), Lang::ZhHans);
        assert_eq!(Lang::from_locale("zh-TW"), Lang::ZhHant);
        assert_eq!(Lang::from_locale("zh-HK"), Lang::ZhHant);
        assert_eq!(Lang::from_locale("zh_Hant_TW"), Lang::ZhHant);
    }

    #[test]
    fn codes_roundtrip() {
        for l in Lang::ALL {
            assert_eq!(Lang::from_code(l.code()), Some(l));
        }
        assert_eq!(Lang::from_code("xx"), None);
    }
}
