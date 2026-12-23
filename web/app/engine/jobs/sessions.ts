// SPDX-License-Identifier: AGPL-3.0-only

import { Session } from '../generated/temperline_wasm'
import { FileSource } from '../io/fileSource'
import { SessionPool } from './sessionPool'

const pool = new SessionPool((file) => new Session(new FileSource(file)))

export const sessionFor = (file: File): Session => pool.get(file)

export const releaseSession = (file: File): void => pool.release(file)
