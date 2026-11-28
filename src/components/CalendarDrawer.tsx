import { useState } from "react";
import type { CalendarEvent } from "../types";

interface CalendarDrawerProps {
  events: CalendarEvent[];
}

export function CalendarDrawer({ events }: CalendarDrawerProps) {
  const [isOpen, setIsOpen] = useState(false);

  const countLabel =
    events.length === 0 ? "Kosong" : `${events.length} agenda`;

  return (
    <section
      aria-label="Jadwal kalender hari ini"
      className="border-t border-[#2D333B] pt-2"
    >
      <button
        type="button"
        onClick={() => setIsOpen((prev) => !prev)}
        aria-expanded={isOpen}
        className="flex w-full items-center justify-between gap-2 rounded-md border border-[#636E7B] bg-[#1B1F24] px-2.5 py-1.5 text-left text-xs transition-colors hover:border-[#4EA8DE] hover:bg-[#232931] active:bg-[#2B333D]"
      >
        <span className="flex items-center gap-1.5 font-medium text-[#E6EDF3]">
          <svg
            aria-hidden="true"
            viewBox="0 0 16 16"
            className={`h-3.5 w-3.5 text-[#9AA4B2] transition-transform ${
              isOpen ? "rotate-180" : ""
            }`}
            fill="none"
            stroke="currentColor"
            strokeWidth="1.75"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <path d="M4 10L8 6L12 10" />
          </svg>
          <span>Jadwal hari ini</span>
        </span>
        <span className="tabular-nums text-[#9AA4B2]">{countLabel}</span>
      </button>

      {isOpen && (
        <div className="mt-2 max-h-40 overflow-y-auto pr-0.5">
          {events.length === 0 ? (
            <p className="px-1 py-1.5 text-xs text-[#9AA4B2]">
              Tidak ada jadwal di kalender hari ini.
            </p>
          ) : (
            <ul className="space-y-1.5">
              {events.map((event) => (
                <li
                  key={event.id}
                  className="flex items-baseline gap-2.5 rounded bg-[#1B1F24] px-2.5 py-1.5 text-xs"
                >
                  <span className="w-[78px] shrink-0 tabular-nums text-[#9AA4B2]">
                    {event.allDay
                      ? "Sepanjang hari"
                      : `${event.startTime} - ${event.endTime}`}
                  </span>
                  <span className="min-w-0 flex-1 text-[#E6EDF3]">
                    {event.title}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </section>
  );
}
