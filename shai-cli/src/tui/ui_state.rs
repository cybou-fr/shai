//! # Урок 203. UiState: enum состояния и модальные окна
//!
//! AppModalState<'a> различает InputShown и PermissionModal.
//! Второй вариант владеет Box<PermissionWidget<'a>>.
//! Enum гарантирует, что в этом поле существует только один вариант.
//! Box размещает виджет в heap и хранит указатель в enum,
//! уменьшая необходимость размещать большой виджет inline.
//! Lifetime 'a описывает допустимые заимствования внутри widget,
//! а не время, в течение которого открыто окно.
//!
//! UiState дополнительно хранит Option<SessionPicker>,
//! Option<AgentPicker> и exit. Option различает отсутствие/наличие
//! виджета. Эти два Option независимы от modal_state, поэтому
//! типовая система не запрещает одновременно активные picker
//! и permission modal. Правила приоритета определяют renderer
//! и обработчики ввода. exit — флаг завершения главного цикла,
//! не подтверждение остановки фонового агента.
//! Default вызывает new; тест проверяет начальный modal и exit,
//! но не все переходы и сочетания виджетов. Код сохранён.

use super::perm::PermissionWidget;

pub enum AppModalState<'a> {
    InputShown,
    PermissionModal { widget: Box<PermissionWidget<'a>> },
}

pub struct UiState<'a> {
    pub modal_state: AppModalState<'a>,
    pub session_picker: Option<super::session_picker::SessionPicker>,
    pub agent_picker: Option<super::agent_picker::AgentPicker>,
    pub exit: bool,
}

impl<'a> UiState<'a> {
    pub fn new() -> Self {
        Self {
            modal_state: AppModalState::InputShown,
            session_picker: None,
            agent_picker: None,
            exit: false,
        }
    }
}

impl<'a> Default for UiState<'a> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_initializes_defaults() {
        let state = UiState::new();
        assert!(state.session_picker.is_none());
        assert!(!state.exit);
        match state.modal_state {
            AppModalState::InputShown => {}
            _ => panic!("expected InputShown variant"),
        }
    }
}
