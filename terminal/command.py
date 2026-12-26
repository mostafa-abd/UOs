"""The words that the app is started with."""


def read_words(words):
    """What a command line asks for: whether tabs come back, the folder, and the command."""
    again, folder, words = False, None, list(words)
    while words:
        word = words.pop(0)
        if word in ('--', '-e'):
            return again, folder, words
        if word == '--again':
            again = True
        elif word.startswith(('--folder=', '--working-directory=')):
            folder = word.split('=', 1)[1]
        else:
            # Other terminals take a command without any sign too.
            return again, folder, [word, *words]
    return again, folder, []
