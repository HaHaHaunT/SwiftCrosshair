//! Stable message keys separate navigation and shape names from UI routing.
//! Add another catalog here when adding a language; persisted profiles use enums, never labels.
pub fn ru(key: &str) -> &'static str {
    match key {
        "nav.home" => "Главная",
        "nav.editor" => "Редактор прицела",
        "nav.draw" => "Рисование",
        "nav.profiles" => "Мои прицелы",
        "nav.monitors" => "Мониторы",
        "nav.apps" => "Приложения",
        "nav.settings" => "Настройки",
        "nav.keys" => "Горячие клавиши",
        "nav.about" => "О программе",
        "shape.dot" => "Точка",
        "shape.cross" => "Крест",
        "shape.gap" => "Крест с разрывом",
        "shape.tee" => "Т-образный",
        "shape.circle" => "Круг",
        "shape.chevron" => "Шеврон",
        "shape.square" => "Квадрат",
        "shape.diamond" => "Ромб",
        _ => "?",
    }
}
