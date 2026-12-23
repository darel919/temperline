// SPDX-License-Identifier: AGPL-3.0-only

const DATABASE = 'temperline'
const STORE = 'handles'
const FOLDER_KEY = 'output-folder'

function openDatabase(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DATABASE, 1)
    request.onupgradeneeded = () => request.result.createObjectStore(STORE)
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error)
  })
}

function runRequest<T>(mode: IDBTransactionMode, operation: (store: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  return openDatabase().then(
    (database) =>
      new Promise<T>((resolve, reject) => {
        const transaction = database.transaction(STORE, mode)
        const request = operation(transaction.objectStore(STORE))
        transaction.oncomplete = () => {
          database.close()
          resolve(request.result)
        }
        transaction.onerror = () => {
          database.close()
          reject(transaction.error)
        }
        transaction.onabort = () => {
          database.close()
          reject(transaction.error)
        }
      }),
  )
}

export async function loadFolderHandle(): Promise<FileSystemDirectoryHandle | null> {
  const stored: unknown = await runRequest('readonly', (store) => store.get(FOLDER_KEY))
  return stored instanceof FileSystemDirectoryHandle ? stored : null
}

export async function saveFolderHandle(handle: FileSystemDirectoryHandle): Promise<void> {
  await runRequest('readwrite', (store) => store.put(handle, FOLDER_KEY))
}

export async function deleteFolderHandle(): Promise<void> {
  await runRequest('readwrite', (store) => store.delete(FOLDER_KEY))
}
