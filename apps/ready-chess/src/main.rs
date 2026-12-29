use chess::{Board, BoardStatus, ChessMove, Color, MoveGen, Piece, Square};
use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Button, Grid, Label, Orientation};
use readyos_ui::{install_styles, tr};
use std::{cell::RefCell, rc::Rc, str::FromStr};

const APP_ID: &str = "org.readyos.chess";

#[derive(Clone)]
struct GameState {
    board: Board,
    history: Vec<Board>,
    selected: Option<Square>,
}

impl Default for GameState {
    fn default() -> Self {
        let board = Board::default();
        Self {
            history: vec![board],
            board,
            selected: None,
        }
    }
}

fn parse_square(name: &str) -> Option<Square> {
    Square::from_str(name).ok()
}

fn parse_move(board: &Board, text: &str) -> Result<Board, String> {
    let chess_move = ChessMove::from_str(text.trim())
        .map_err(|_| "Usa la notazione UCI, ad esempio e2e4.".to_owned())?;
    if !board.legal(chess_move) {
        return Err("Mossa non legale in questa posizione.".to_owned());
    }
    Ok(board.make_move_new(chess_move))
}

fn promotion_piece(board: &Board, from: Square, to: Square) -> Option<char> {
    if board.piece_on(from) != Some(Piece::Pawn) {
        return None;
    }

    let promotion_rank = match board.side_to_move() {
        Color::White => '8',
        Color::Black => '1',
    };
    to.to_string()
        .ends_with(promotion_rank)
        .then_some('q')
}

fn piece_glyph(piece: Piece, color: Color) -> &'static str {
    match (piece, color) {
        (Piece::King, Color::White) => "♔",
        (Piece::Queen, Color::White) => "♕",
        (Piece::Rook, Color::White) => "♖",
        (Piece::Bishop, Color::White) => "♗",
        (Piece::Knight, Color::White) => "♘",
        (Piece::Pawn, Color::White) => "♙",
        (Piece::King, Color::Black) => "♚",
        (Piece::Queen, Color::Black) => "♛",
        (Piece::Rook, Color::Black) => "♜",
        (Piece::Bishop, Color::Black) => "♝",
        (Piece::Knight, Color::Black) => "♞",
        (Piece::Pawn, Color::Black) => "♟︎",
    }
}

fn square_name(file: char, rank: char) -> String {
    format!("{file}{rank}")
}

fn board_status(board: &Board) -> String {
    match board.status() {
        BoardStatus::Ongoing => match board.side_to_move() {
            Color::White => "Tocca al Bianco".to_owned(),
            Color::Black => "Tocca al Nero".to_owned(),
        },
        BoardStatus::Checkmate => {
            if board.side_to_move() == Color::White {
                "Scacco matto — vince il Nero".to_owned()
            } else {
                "Scacco matto — vince il Bianco".to_owned()
            }
        }
        BoardStatus::Stalemate => "Patta per stallo".to_owned(),
    }
}

fn render_board(board: &Board, buttons: &[Button]) {
    for rank in (1..=8).rev() {
        for file in 0..8 {
            let square_text = square_name((b'a' + file) as char, char::from(b'0' + rank));
            let Some(square) = parse_square(&square_text) else {
                continue;
            };
            let index = usize::from((8 - rank) * 8 + file);
            let Some(button) = buttons.get(index) else {
                continue;
            };
            let label = board
                .piece_on(square)
                .zip(board.color_on(square))
                .map(|(piece, color)| piece_glyph(piece, color))
                .unwrap_or(" ");
            button.set_label(label);
        }
    }
}

fn update_status(board: &Board, label: &Label) {
    let status = board_status(board);
    let legal_moves = MoveGen::new_legal(board).len();
    if board.status() == BoardStatus::Ongoing {
        label.set_text(&format!("{status} · {legal_moves} legal moves"));
    } else {
        label.set_text(&status);
    }
}

fn handle_square(
    square: Square,
    state: &Rc<RefCell<GameState>>,
    buttons: &Rc<RefCell<Vec<Button>>>,
    status: &Label,
) {
    let mut game = state.borrow_mut();
    if game.board.status() != BoardStatus::Ongoing {
        return;
    }

    match game.selected {
        None => {
            if game.board.color_on(square) == Some(game.board.side_to_move()) {
                game.selected = Some(square);
                status.set_text(&format!("Selected {square}. Choose a destination."));
            }
        }
        Some(from) if from == square => {
            game.selected = None;
            update_status(&game.board, status);
        }
        Some(from) => {
            let mut uci = format!("{from}{square}");
            if let Some(piece) = promotion_piece(&game.board, from, square) {
                uci.push(piece);
            }

            match parse_move(&game.board, &uci) {
                Ok(next_board) => {
                    game.board = next_board;
                    let snapshot = game.board.clone();
                    game.history.push(snapshot);
                    game.selected = None;
                    update_status(&game.board, status);
                }
                Err(_) if game.board.color_on(square) == Some(game.board.side_to_move()) => {
                    game.selected = Some(square);
                    status.set_text(&format!("Selected {square}. Choose a destination."));
                }
                Err(_) => status.set_text(tr("Illegal move. Select another destination.").as_ref()),
            }
        }
    }

    let current = game.board.clone();
    drop(game);
    render_board(&current, &buttons.borrow());
}

fn build_ui(app: &Application) {
    install_styles();

    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(18);
    root.set_margin_bottom(18);
    root.set_margin_start(18);
    root.set_margin_end(18);

    let title = Label::new(Some(tr("Ready Chess").as_ref()));
    title.add_css_class("title-2");
    title.set_halign(gtk::Align::Start);
    root.append(&title);

    let status = Label::new(Some(tr("Local game · White moves first").as_ref()));
    status.set_halign(gtk::Align::Start);
    root.append(&status);

    let grid = Grid::builder()
        .column_spacing(1)
        .row_spacing(1)
        .column_homogeneous(true)
        .row_homogeneous(true)
        .build();
    grid.set_halign(gtk::Align::Center);
    let state = Rc::new(RefCell::new(GameState::default()));
    let buttons = Rc::new(RefCell::new(Vec::with_capacity(64)));

    for rank in (1..=8).rev() {
        for file in 0..8 {
            let square_text = square_name((b'a' + file) as char, char::from(b'0' + rank));
            let Some(square) = parse_square(&square_text) else {
                continue;
            };
            let button = Button::with_label(" ");
            button.set_size_request(58, 58);
            button.set_tooltip_text(Some(&square_text));
            let game = Rc::clone(&state);
            let all_buttons = Rc::clone(&buttons);
            let status_label = status.clone();
            button.connect_clicked(move |_| {
                handle_square(square, &game, &all_buttons, &status_label)
            });
            buttons.borrow_mut().push(button.clone());
            grid.attach(&button, i32::from(file), i32::from(8 - rank), 1, 1);
        }
    }

    let actions = GtkBox::new(Orientation::Horizontal, 8);
    let undo = Button::with_label(tr("Undo").as_ref());
    let restart = Button::with_label(tr("New game").as_ref());
    actions.append(&undo);
    actions.append(&restart);

    undo.connect_clicked({
        let state = Rc::clone(&state);
        let buttons = Rc::clone(&buttons);
        let status = status.clone();
        move |_| {
            let mut game = state.borrow_mut();
            if game.history.len() > 1 {
                game.history.pop();
                if let Some(previous) = game.history.last().cloned() {
                    game.board = previous;
                }
            }
            game.selected = None;
            let current = game.board;
            drop(game);
            render_board(&current, &buttons.borrow());
            update_status(&current, &status);
        }
    });

    restart.connect_clicked({
        let state = Rc::clone(&state);
        let buttons = Rc::clone(&buttons);
        let status = status.clone();
        move |_| {
            *state.borrow_mut() = GameState::default();
            let board = state.borrow().board;
            render_board(&board, &buttons.borrow());
            update_status(&board, &status);
        }
    });

    root.append(&grid);
    root.append(&actions);
    update_status(&state.borrow().board, &status);
    render_board(&state.borrow().board, &buttons.borrow());

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Ready Chess")
        .default_width(560)
        .default_height(650)
        .child(&root)
        .build();
    window.present();
}

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

#[cfg(test)]
mod tests {
    use super::{Board, ChessMove, MoveGen, Square, parse_move};
    use std::str::FromStr;

    #[test]
    fn start_position_has_twenty_legal_moves() {
        assert_eq!(MoveGen::new_legal(&Board::default()).len(), 20);
    }

    #[test]
    fn accepts_a_legal_opening_sequence() {
        let board = Board::default();
        let board = parse_move(&board, "e2e4").unwrap();
        let board = parse_move(&board, "e7e5").unwrap();
        let board = parse_move(&board, "g1f3").unwrap();
        assert_eq!(board.side_to_move(), chess::Color::Black);
    }

    #[test]
    fn rejects_illegal_moves_without_panicking() {
        assert!(parse_move(&Board::default(), "e1e8").is_err());
    }

    #[test]
    fn promotion_move_is_accepted_by_the_engine() {
        let board = Board::from_str("7k/P7/8/8/8/8/8/7K w - - 0 1").unwrap();
        let promotion = ChessMove::from_str("a7a8q").unwrap();
        assert!(board.legal(promotion));
    }

    #[test]
    fn detects_white_pawn_promotion_on_eighth_rank() {
        let board = Board::from_str("7k/P7/8/8/8/8/8/7K w - - 0 1").unwrap();
        let from = Square::from_str("a7").unwrap();
        let to = Square::from_str("a8").unwrap();
        assert_eq!(super::promotion_piece(&board, from, to), Some('q'));
    }

    #[test]
    fn detects_black_pawn_promotion_on_first_rank() {
        let board = Board::from_str("7k/8/8/8/8/8/7p/K7 b - - 0 1").unwrap();
        let from = Square::from_str("h2").unwrap();
        let to = Square::from_str("h1").unwrap();
        assert_eq!(super::promotion_piece(&board, from, to), Some('q'));
    }

    #[test]
    fn does_not_promote_a_piece_that_is_not_a_pawn() {
        let board = Board::default();
        let from = Square::from_str("g1").unwrap();
        let to = Square::from_str("f3").unwrap();
        assert_eq!(super::promotion_piece(&board, from, to), None);
    }
}
