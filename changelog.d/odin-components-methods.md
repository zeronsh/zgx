---
section: added
---
- **Odin: dates, times and the toasts showing, as zgx-components' `CalendarDate`, `TimeOfDay` and `Toaster` give them** (`bindings/odin`, zgx-c):
  - `ui.Date` with `ui.date`, `ui.date_parse` and `ui.date_string` (a calendar's "2026-10-23"), `ui.date_days` and `ui.date_from_days` (days from 1970), `ui.date_weekday`, `ui.date_add_days`, `ui.date_add_months` (the month's last day when it has fewer), `ui.date_first_of_month`, `ui.date_clamp` and `ui.date_today`.
  - `ui.Time_Of_Day` with `ui.time_of_day`, `ui.time_of_day_parse`, `ui.time_of_day_string` (a time field's "09:30") and `ui.time_of_day_now`.
  - `ui.toasts_showing()` (each toast's id and title, oldest first; followed in an effect) and `ui.clear_toasts()`.
  - `odin_parity` now lists every zgx-components method, each mapped to its Odin proc or field.
