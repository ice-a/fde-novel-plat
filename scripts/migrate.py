"""Extract only manuscripts from the old SQLite file without modifying it."""
import json
import sqlite3
from pathlib import Path
from uuid import uuid4


def export(database: Path, destination: Path):
    db = sqlite3.connect(database.resolve().as_uri() + '?mode=ro', uri=True)
    books = []
    try:
        for book_id, title in db.execute('SELECT id, title FROM books ORDER BY created_at'):
            chapters = [dict(id=str(uuid4()), title=name, markdown=body) for name, body in db.execute(
                'SELECT title, markdown FROM chapters WHERE book_id=? ORDER BY ord, created_at', (book_id,))]
            if chapters:
                books.append(dict(id=str(uuid4()), title=title, chapters=chapters))
        drafts = [dict(id=str(uuid4()), title=f'{book} · {name}', markdown=body)
                  for book, name, body in db.execute('SELECT book_title, title, content FROM browser_drafts')]
        if drafts:
            books.append(dict(id=str(uuid4()), title='旧版草稿', chapters=drafts))
    finally:
        db.close()
    if not books:
        raise ValueError('没有找到稿件')
    with destination.open('x', encoding='utf8') as file:
        json.dump(dict(version=1, books=books, selected=books[0]['chapters'][0]['id']), file, ensure_ascii=False)
    print(f'{len(books)} books, {sum(len(book["chapters"]) for book in books)} entries')


if __name__ == '__main__':
    data = Path(__file__).resolve().parents[1] / 'apps/publisher/data'
    export(data / 'inkcase.db', data / 'inkcase-local.json')
