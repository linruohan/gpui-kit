use gpui::{
    App, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StyleRefinement, Styled, TextAlign, Window, blue, div, green,
    prelude::FluentBuilder as _, px, red,
};
use jiff::civil::Weekday;
use rust_i18n::t;

use crate::{ActiveTheme, Icon, IconName, Sizable, Size, StyledExt as _};
use crate::{h_flex, v_flex};

use gpui_base::{Calendar as BaseCalendar, CalendarItemKind, LayoutDirection};
pub use gpui_base::{CalendarEvent, CalendarState, Date, Matcher};
use jiff::civil;

/// 返回指定日期对应的节假日文案，格式为 `"{日} {节日名} {休|班}"`。
///
/// 优先使用法定节假日（含调班标记）；否则依次匹配节气、农历节日、
/// 公历节日，最后回退到农历日名，并在周末追加 `休`。
pub fn get_holiday_by_tyme4rs(date: civil::Date) -> String {
    use tyme4rs::tyme::{
        Culture, holiday::LEGAL_HOLIDAY_NAMES, lunar::LUNAR_DAY_NAMES, solar::SolarDay,
    };

    let solar_day = SolarDay::from_ymd(
        date.year() as isize,
        date.month() as usize,
        date.day() as usize,
    );
    let week = solar_day.get_week().get_index();
    if let Some(holiday) = solar_day.get_legal_holiday() {
        format!(
            "{} {} {}",
            date.day(),
            LEGAL_HOLIDAY_NAMES[holiday.get_index()],
            if holiday.is_work() { "班" } else { "休" }
        )
    } else {
        let lunar = solar_day.get_lunar_day();
        // 农历传统节日
        let lunar_festival = lunar.get_festival();
        // 阳历现代节日
        let solar_festival = solar_day.get_festival();
        let lunar_day_name = LUNAR_DAY_NAMES[lunar.get_day() - 1].to_string();
        let jieqi = solar_day.get_term_day();
        let jieqi_index = jieqi.get_day_index();

        format!(
            "{} {} {}",
            date.day(),
            if jieqi_index == 0 {
                jieqi.get_name()
            } else if let Some(lu_fe) = lunar_festival {
                lu_fe.get_name()
            } else if let Some(so_fe) = solar_festival {
                so_fe.get_name()
            } else {
                lunar_day_name
            },
            if week == 0 || week == 6 { "休" } else { "" }
        )
    }
}
fn month_name(month: i32) -> SharedString {
    match month {
        1 => t!("Calendar.month.January"),
        2 => t!("Calendar.month.February"),
        3 => t!("Calendar.month.March"),
        4 => t!("Calendar.month.April"),
        5 => t!("Calendar.month.May"),
        6 => t!("Calendar.month.June"),
        7 => t!("Calendar.month.July"),
        8 => t!("Calendar.month.August"),
        9 => t!("Calendar.month.September"),
        10 => t!("Calendar.month.October"),
        11 => t!("Calendar.month.November"),
        12 => t!("Calendar.month.December"),
        _ => "".into(),
    }
    .into()
}

fn year_first(locale: &str) -> bool {
    t!("Calendar.year_first", locale = locale) == "true"
}

fn uses_compact_text(kind: CalendarItemKind) -> bool {
    kind == CalendarItemKind::Month
}

/// Styled facade for the complete behavior and structure in `gpui-base`.
#[derive(IntoElement)]
pub struct Calendar {
    id: ElementId,
    size: Size,
    state: Entity<CalendarState>,
    style: StyleRefinement,
    number_of_months: usize,
    first_day_of_week: Weekday,
}

impl Calendar {
    pub fn new(state: &Entity<CalendarState>) -> Self {
        Self {
            id: ("calendar", state.entity_id()).into(),
            size: Size::default(),
            state: state.clone(),
            style: StyleRefinement::default(),
            number_of_months: 1,
            first_day_of_week: Weekday::Monday,
        }
    }
    pub fn number_of_months(mut self, count: usize) -> Self {
        self.number_of_months = count;
        self
    }
    /// Set the first day of the week for the calendar.
    pub fn first_day_of_week(mut self, day: Weekday) -> Self {
        self.first_day_of_week = day;
        self
    }
}
impl Sizable for Calendar {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}
impl Styled for Calendar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Calendar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = self.size;
        let month_count = self.number_of_months.max(1) as f32;
        BaseCalendar::new(self.id, &self.state)
            .number_of_months(self.number_of_months)
            .first_day_of_week(self.first_day_of_week)
            .year_first(year_first(&crate::locale()))
            .label(|kind, value| match kind {
                CalendarItemKind::Previous => "‹".into(),
                CalendarItemKind::Next => "›".into(),
                CalendarItemKind::MonthToggle | CalendarItemKind::Month => month_name(value),
                CalendarItemKind::Weekday => match value {
                    0 => t!("Calendar.week.0"),
                    1 => t!("Calendar.week.1"),
                    2 => t!("Calendar.week.2"),
                    3 => t!("Calendar.week.3"),
                    4 => t!("Calendar.week.4"),
                    5 => t!("Calendar.week.5"),
                    _ => t!("Calendar.week.6"),
                }
                .into(),
                _ => value.to_string().into(),
            })
            .item(move |item, state, _, cx| {
                let item = match state.kind() {
                    // Previous points toward the start edge: the right in RTL.
                    CalendarItemKind::Previous => item
                        .clear_children()
                        .child(Icon::new(start_chevron(cx)).size_4()),
                    CalendarItemKind::Next => item
                        .clear_children()
                        .child(Icon::new(end_chevron(cx)).size_4()),
                    CalendarItemKind::Day => {
                        if let Some(date) = state.date() {
                            // get_holiday_by_tyme4rs returns "{day} {name} [{休|班}]"
                            let label_str = get_holiday_by_tyme4rs(date);
                            let holiday_parts: Vec<&str> = label_str.split(' ').collect();
                            let day = holiday_parts[0].to_string();
                            let holiday = holiday_parts.get(1).unwrap_or(&"").to_string();
                            let flag = holiday_parts.get(2).unwrap_or(&"").to_string();

                            let jieqi_list: &[&str] = &[
                                "冬至", "小寒", "大寒", "立春", "雨水", "惊蛰", "春分", "清明",
                                "谷雨", "立夏", "小满", "芒种", "夏至", "小暑", "大暑", "立秋",
                                "处暑", "白露", "秋分", "寒露", "霜降", "立冬", "小雪", "大雪",
                            ];
                            let is_jieqi = jieqi_list.contains(&holiday.as_str());

                            item.clear_children().child(
                                v_flex()
                                    .text_align(TextAlign::Center)
                                    .child(
                                        h_flex()
                                            .items_start()
                                            .justify_around()
                                            .gap_1()
                                            .child(div().left(px(3.)).child(day))
                                            .child(
                                                div()
                                                    .top(px(0.))
                                                    .right(px(0.))
                                                    .text_size(px(9.))
                                                    .text_color(green())
                                                    .child(flag.clone())
                                                    .when(flag == "班", |this| {
                                                        this.text_color(red())
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .top(px(-5.))
                                            .text_color(cx.theme().muted_foreground)
                                            .text_size(px(9.))
                                            .child(holiday.clone())
                                            .when(is_jieqi, |this| this.text_color(blue()))
                                            .when(holiday.len() > 6 && !is_jieqi, |this| {
                                                this.text_color(green())
                                            })
                                            .when(flag == "班", |this| this.text_color(red())),
                                    ),
                            )
                        } else {
                            item
                        }
                    }
                    _ => item,
                };
                item.map(|this| match size {
                    Size::Small => this.size_7().rounded(cx.theme().radius / 2.),
                    Size::Large => this.size_10().rounded(cx.theme().radius * 2.),
                    _ => this.size_8().rounded(cx.theme().radius),
                })
                .flex()
                .items_center()
                .justify_center()
                .when(
                    state.kind() != CalendarItemKind::Weekday,
                    |this| match size {
                        Size::Small => this.text_xs(),
                        _ => this.text_sm(),
                    },
                )
                .when(state.kind() == CalendarItemKind::Weekday, |this| {
                    this.text_xs()
                        .font_normal()
                        .text_color(cx.theme().muted_foreground)
                })
                .when(uses_compact_text(state.kind()), |this| this.text_xs())
                .when(
                    matches!(
                        state.kind(),
                        CalendarItemKind::MonthToggle | CalendarItemKind::YearToggle
                    ),
                    |this| this.text_sm().font_medium(),
                )
                .when(
                    matches!(
                        state.kind(),
                        CalendarItemKind::Month | CalendarItemKind::MonthToggle
                    ),
                    |this| {
                        this.when(state.kind() == CalendarItemKind::Month, |this| {
                            this.w_full().my_1()
                        })
                        .when(state.kind() == CalendarItemKind::MonthToggle, |this| {
                            this.w_auto().px_2()
                        })
                    },
                )
                .when(
                    matches!(
                        state.kind(),
                        CalendarItemKind::Year | CalendarItemKind::YearToggle
                    ),
                    |this| {
                        this.when(state.kind() == CalendarItemKind::Year, |this| {
                            this.w_full().my_1()
                        })
                        .when(state.kind() == CalendarItemKind::YearToggle, |this| {
                            this.w_auto().px_2()
                        })
                    },
                )
                .when(state.is_muted(), |this| {
                    this.text_color(cx.theme().muted_foreground)
                        .when(state.is_disabled(), |this| this.opacity(0.5))
                })
                .when(state.is_in_range(), |this| {
                    this.bg(cx.theme().accent)
                        .text_color(cx.theme().accent_foreground)
                })
                .when(
                    !state.is_active()
                        && !state.is_disabled()
                        && state.kind() != CalendarItemKind::Weekday,
                    |this| {
                        this.hover(|this| {
                            this.bg(cx.theme().tokens.secondary_hover)
                                .text_color(cx.theme().foreground)
                        })
                    },
                )
                .when(state.is_active(), |this| {
                    this.bg(cx.theme().tokens.primary)
                        .text_color(cx.theme().primary_foreground)
                })
                .when(state.is_today() && !state.is_active(), |this| {
                    this.bg(cx.theme().accent)
                        .text_color(cx.theme().accent_foreground)
                })
                .into_any_element()
            })
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
            .p_3()
            .gap_0p5()
            .map(|this| match size {
                Size::Small => this.w(px(220.) * month_count),
                Size::Large => this.w(px(304.) * month_count),
                _ => this.w(px(248.) * month_count),
            })
            .refine_style(&self.style)
    }
}

fn start_chevron(cx: &App) -> IconName {
    if LayoutDirection::global(cx).is_rtl() {
        IconName::ChevronRight
    } else {
        IconName::ChevronLeft
    }
}

fn end_chevron(cx: &App) -> IconName {
    if LayoutDirection::global(cx).is_rtl() {
        IconName::ChevronLeft
    } else {
        IconName::ChevronRight
    }
}

#[cfg(test)]
mod tests {
    use super::{CalendarItemKind, Date, uses_compact_text, year_first};

    #[test]
    fn date_display_is_stable() {
        assert_eq!(
            Date::Single(Some(jiff::civil::date(2024, 8, 3))).to_string(),
            "2024-08-03"
        );
        assert_eq!(Date::Single(None).to_string(), "nil");
    }

    #[test]
    fn only_month_options_use_compact_text() {
        assert!(uses_compact_text(CalendarItemKind::Month));
        assert!(!uses_compact_text(CalendarItemKind::MonthToggle));
        assert!(!uses_compact_text(CalendarItemKind::Day));
    }

    #[test]
    fn year_first_follows_the_locale() {
        for locale in ["ja", "ko", "zh-CN", "zh-HK", "zh-TW"] {
            assert!(year_first(locale), "{locale} puts the year first");
        }
        for locale in ["en", "fr", "ru"] {
            assert!(!year_first(locale), "{locale} puts the month first");
        }
    }
}
